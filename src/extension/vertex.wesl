import bevy_pbr::render::mesh_view_bindings::globals;
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_visibility_range_dither_level};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::forward_io::{Vertex, decompress_vertex};

import package::wind::forward_sss_io::VertexOutput;
import package::wind::types::InstanceInfo;
import package::wind::displace::displace_vertex_and_calc_normal;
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

    let world_from_local = get_world_from_local(vertex.instance_index);

    // Instance
    var instance: InstanceInfo;
    instance.world_from_local = world_from_local;
    instance.instance_position = instance.world_from_local[3];
    instance.wrapped_time = globals.time;
    instance.instance_index = vertex.instance_index;
    instance.seed = wind_entity_seed(instance.instance_position.xyz);

    // Sampled per vertex so gusts move through large meshes.
    let wind = resolve_wind(
        material_uniforms.wind,
        wind_ix,
        (world_from_local * vec4<f32>(vertex.position, 1.0)).xyz,
        false,
    );
    let phase = unpack2x16unorm(instance.seed);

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

    // Displacement
    let displaced = displace_vertex_and_calc_normal(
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

    @if(VERTEX_POSITIONS) {
        out.position = position_world_to_clip(displaced.world_position.xyz);
        out.world_position = displaced.world_position;
    }

    @if(VERTEX_NORMALS)
    out.world_normal = displaced.world_normal;

    @if(VERTEX_UVS_A)
    out.uv = vertex.uv;
    @if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

    @if(VERTEX_TANGENTS)
    out.world_tangent = displaced.world_tangent;

    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex.instance_index;

    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = get_visibility_range_dither_level(
        vertex.instance_index, world_from_local[3]);

    @if(SUBSURFACE_SCATTERING) {
        let local_pos = vertex.position;

        let height = wind.aabb_max.y - wind.aabb_min.y;

        let inverse_height = 1.0 / max(height, 0.00001);

        // TODO support thickness texture instead of `thinness_factor`
        out.thinness_factor = saturate((local_pos.y - wind.aabb_min.y) * inverse_height);
    }

    return out;
}
