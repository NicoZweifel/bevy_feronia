import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_render::globals::Globals;

import bevy_eidolon::render::bindings::instance_uniforms;
import bevy_eidolon::render::utils;
import bevy_eidolon::render::io_types::Vertex;

import package::instancing::bindings::material_uniforms;
import package::wind::types::InstanceInfo;
import package::wind::displace::{displace_vertex_and_calc_normal, displace_vertex_position};
import package::wind::bindings::{resolve_wind, wind_no_indices};

@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
@if(PREPASS_FRAGMENT && MOTION_VECTOR_PREPASS)
import bevy_pbr::prepass::bindings::previous_view_uniforms;
@if(PREPASS_FRAGMENT && VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@group(0) @binding(1) var<uniform> globals: Globals;

struct PrepassVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) previous_world_position: vec4<f32>,

    @if(NORMAL_PREPASS)
    @location(2) world_normal: vec3<f32>,
    @if(NORMAL_PREPASS && VERTEX_TANGENTS)
    @location(3) world_tangent: vec4<f32>,

    @if(VISIBILITY_RANGE_DITHER)
    @location(4) @interpolate(flat) visibility_range_dither: i32,
};


@vertex
fn vertex(vertex: Vertex) -> PrepassVertexOutput {
    var out: PrepassVertexOutput;
    var scale = vertex.i_pos_scale.w;
    var translation = vertex.i_pos_scale.xyz;

    let batch = instance_uniforms[vertex.i_batch_id];

    @if(BILLBOARDING)
    let final_matrix = batch.world_from_local * mat4x4<f32>(
        vec4<f32>(scale, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, scale, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, scale, 0.0),
        vec4<f32>(translation, 1.0)
    );
    @else
    let final_matrix = utils::calc_instance_world_matrix(
        vertex.i_pos_scale,
        vertex.i_rotation,
        batch.world_from_local
    );

    @if(STATIC_BEND)
    let static_bend = material_uniforms.static_bend_direction
                    * material_uniforms.static_bend_strength;
    @else
    let static_bend = vec2<f32>(0.0);

    // Current Frame
    let wind = resolve_wind(
        material_uniforms.wind,
        wind_no_indices(),
        final_matrix[3].xyz,
        false,
    );
    let phase = unpack2x16unorm(vertex.i_seed);

    var instance: InstanceInfo;
    instance.world_from_local = final_matrix;
    instance.instance_position = final_matrix[3];
    instance.wrapped_time = globals.time;
    instance.instance_index = vertex.i_index;
    instance.edge_correction_factor = material_uniforms.edge_correction_factor;
    instance.seed = vertex.i_seed;

    @if(VERTEX_NORMALS)
    let v_normal = vertex.normal;
    @else
    let v_normal = vec3<f32>(0.0, 0.0, 1.0);
    @if(VERTEX_TANGENTS)
    let v_tangent = vertex.tangent;
    @else
    let v_tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
    @if(VERTEX_UVS_A)
    let v_uv = vertex.uv;
    @else
    let v_uv = vec2<f32>(0.0);

    @if(NORMAL_PREPASS) {
        let displaced = displace_vertex_and_calc_normal(
            wind,
            phase,
            vertex.position,
            instance,
            static_bend,
            material_uniforms.static_bend_control_point,
            material_uniforms.static_bend_min_max,
            v_normal,
            v_tangent,
            v_uv
        );

        out.world_position = displaced.world_position;
        out.clip_position = position_world_to_clip(out.world_position.xyz);
        out.world_normal = displaced.world_normal;
        @if(VERTEX_TANGENTS)
        out.world_tangent = displaced.world_tangent;
    } @else {
        let world_pos = displace_vertex_position(
            wind, phase, vertex.position, instance,
            static_bend,
            material_uniforms.static_bend_control_point,
            material_uniforms.static_bend_min_max,
        );
        out.world_position = vec4<f32>(world_pos, 1.0);
    }

    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = utils::get_visibility_range_dither_level(
        batch.visibility_range,
        final_matrix[3]
    );

    // Previous Frame
    @if(MOTION_VECTOR_PREPASS) {
        let prev_final_matrix = utils::calc_instance_world_matrix(
            vertex.i_pos_scale,
            vertex.i_rotation,
            batch.previous_world_from_local
        );

        let wind_prev = resolve_wind(
            material_uniforms.wind,
            wind_no_indices(),
            prev_final_matrix[3].xyz,
            true,
        );

        var instance_prev: InstanceInfo;
        instance_prev.world_from_local = prev_final_matrix;
        instance_prev.instance_position = prev_final_matrix[3];
        instance_prev.wrapped_time = globals.time - globals.delta_time;
        instance_prev.instance_index = vertex.i_index;
        instance_prev.edge_correction_factor = material_uniforms.edge_correction_factor;
        instance_prev.seed = vertex.i_seed;

        let world_pos_prev = displace_vertex_position(
            wind_prev, phase, vertex.position, instance_prev,
            static_bend,
            material_uniforms.static_bend_control_point,
            material_uniforms.static_bend_min_max,
        );

        out.previous_world_position = vec4<f32>(world_pos_prev, 1.0);
    }

    return out;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: PrepassVertexOutput) -> FragmentOutput {
    var out: FragmentOutput;

    @if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(
        in.clip_position,
        in.visibility_range_dither
    );

    @if(NORMAL_PREPASS)
    out.normal = vec4(in.world_normal * 0.5 + vec3(0.5), 1.0);

    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;

    @if(MOTION_VECTOR_PREPASS) {
        let clip_position_t = view.unjittered_clip_from_world * in.world_position;
        let clip_position = clip_position_t.xy / clip_position_t.w;
        let previous_clip_position_t = previous_view_uniforms.clip_from_world * in.previous_world_position;
        let previous_clip_position = previous_clip_position_t.xy / previous_clip_position_t.w;

        out.motion_vector = (clip_position - previous_clip_position) * vec2(0.5, -0.5);
    }

    return out;
}
