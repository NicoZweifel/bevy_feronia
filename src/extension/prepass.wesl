import bevy_pbr::render::mesh_functions::{
    get_world_from_local,
    get_visibility_range_dither_level,
    mesh_tangent_local_to_world,
    get_previous_world_from_local,
    mesh_normal_local_to_world
};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
import bevy_render::globals::Globals;

import package::wind::types::{DisplacedVertex, InstanceInfo};
import package::wind::displace::{displace_vertex_and_calc_normal, displace_vertex_position};
import package::wind::bindings::resolve_wind;
import package::wind::volume::wind_entity_seed;

@if(BINDLESS)
import bevy_pbr::render::mesh_bindings::mesh;
@if(BINDLESS)
import package::extension::bindings::material_uniforms_array;
@if(BINDLESS)
import package::wind::bindings::wind_affected_material_indices;
@if(!BINDLESS)
import package::extension::bindings::material_uniforms;
@if(!BINDLESS)
import package::wind::bindings::wind_no_indices;

@group(0) @binding(1) var<uniform> globals: Globals;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);

    @if(BINDLESS)
    let slot = mesh[vertex.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    @if(BINDLESS)
    let wind_ix = wind_affected_material_indices[slot];
    @if(BINDLESS)
    let material_uniforms = material_uniforms_array[wind_ix.material];
    @if(!BINDLESS)
    let wind_ix = wind_no_indices();

    // Current Frame
    let world_from_local = get_world_from_local(vertex.instance_index);

    // Instance
    var instance: InstanceInfo;
    instance.world_from_local = world_from_local;
    instance.instance_position = instance.world_from_local[3];
    instance.wrapped_time = globals.time;
    instance.instance_index = vertex.instance_index;
    instance.seed = wind_entity_seed(instance.instance_position.xyz);

    let wind = resolve_wind(
        material_uniforms.wind,
        wind_ix,
        (world_from_local * vec4<f32>(vertex.position, 1.0)).xyz,
        false,
    );
    let phase = unpack2x16unorm(instance.seed);

    var static_shadows = false;

    @if(STATIC_SHADOW && !MOTION_VECTOR_PREPASS)
    static_shadows = true;

    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_NORMALS)
    let v_normal = vertex.normal;
    @else
    let v_normal = vec3<f32>(0.0, 0.0, 1.0);
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_TANGENTS)
    let v_tangent = vertex.tangent;
    @else
    let v_tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
    @if(VERTEX_UVS_A)
    let v_uv = vertex.uv;
    @else
    let v_uv = vec2<f32>(0.0);

    // Displacement
    var displaced: DisplacedVertex;
    if static_shadows {
        displaced.world_position = (instance.world_from_local * vec4<f32>(vertex.position, 1.0));

        @if(VERTEX_NORMALS)
        displaced.world_normal = mesh_normal_local_to_world(v_normal, instance.instance_index);
        @else
        displaced.world_normal = vec3<f32>(0.0, 0.0, 1.0);

        @if(VERTEX_TANGENTS) {
            displaced.world_tangent = mesh_tangent_local_to_world(instance.world_from_local, v_tangent, instance.instance_index);
        } @else {
            const local_fallback_tangent: vec4<f32> = vec4<f32>(1.0, 0.0, 0.0, 1.0);
            let world_tangent_xyz = (instance.world_from_local * vec4<f32>(local_fallback_tangent.xyz, 0.0)).xyz;

            displaced.world_tangent = vec4<f32>(normalize(world_tangent_xyz), local_fallback_tangent.w);
        }
    } else {
        displaced = displace_vertex_and_calc_normal(
            wind,
            phase,
            vertex.position,
            instance,
            vec2<f32>(0.0),
            vec2<f32>(0.0),
            vec2<f32>(0.0),
            v_normal,
            v_tangent,
            v_uv
        );
    }

    @if(VERTEX_POSITIONS) {
        out.position = position_world_to_clip(displaced.world_position.xyz);
        out.world_position = displaced.world_position;
    }

    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_NORMALS)
    out.world_normal = displaced.world_normal;

    @if(VERTEX_UVS_A)
    out.uv = vertex.uv;
    @if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_TANGENTS)
    out.world_tangent = displaced.world_tangent;

    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex.instance_index;

    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = get_visibility_range_dither_level(
        vertex.instance_index, world_from_local[3]);

    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }

    // Previous Frame
    @if(MOTION_VECTOR_PREPASS) {
        var instance_prev: InstanceInfo;
        instance_prev.world_from_local = get_previous_world_from_local(vertex.instance_index);
        instance_prev.instance_position = instance_prev.world_from_local[3];
        instance_prev.wrapped_time = globals.time - globals.delta_time;
        instance_prev.instance_index = vertex.instance_index;

        // Seeded from the current position, so a moving entity keeps its phase.
        instance_prev.seed =
            wind_entity_seed(get_world_from_local(vertex.instance_index)[3].xyz);

        let wind_prev = resolve_wind(
            material_uniforms.wind,
            wind_ix,
            (instance_prev.world_from_local * vec4<f32>(vertex.position, 1.0)).xyz,
            true,
        );
        let phase_prev = unpack2x16unorm(instance_prev.seed);

        let world_pos_prev = displace_vertex_position(
            wind_prev,
            phase_prev,
            vertex.position,
            instance_prev,
            vec2<f32>(0.0),
            vec2<f32>(0.0),
            vec2<f32>(0.0),
        );

        out.previous_world_position = vec4<f32>(world_pos_prev, 1.0);
    }

    return out;
}
