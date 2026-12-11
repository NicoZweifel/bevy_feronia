import package::wind::types::{SampledNoise, InstanceInfo};
import package::wind::wind::Wind;

@if(WIND_AFFECTED && BINDLESS)
import bevy_pbr::render::mesh_bindings::mesh;
@if(WIND_AFFECTED && BINDLESS)
import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d};
@if(WIND_AFFECTED && BINDLESS)
import package::wind::bindings::wind_affected_material_indices;
@if(WIND_AFFECTED && !BINDLESS)
import package::wind::bindings::{noise_texture, noise_texture_sampler};

fn sample_noise(instance: InstanceInfo, wind: Wind, local_vertex_pos: vec3<f32>) -> SampledNoise {
    var noise: SampledNoise;

    @if(WIND_AFFECTED) {
        @if(BINDLESS)
        let slot = mesh[instance.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
        @if(BINDLESS)
        let noise_texture =  bindless_textures_2d[wind_affected_material_indices[slot].noise_texture];
        @if(BINDLESS)
        let noise_texture_sampler = bindless_samplers_filtering[wind_affected_material_indices[slot].noise_texture_sampler];

        // Need to use local_vertex_pos here.
        // Sampling the same noise for neighbors, breaks motion vectors / DLSS / TAA
        let world_pos = (instance.world_from_local * vec4<f32>(local_vertex_pos, 1.0)).xyz;

        let base_uv = world_pos.xz * wind.noise_scale;
        let uv_scroll_offset = instance.wrapped_time * wind.scroll_speed * wind.direction;
        let tex_coord = base_uv + uv_scroll_offset;

        @if(WIND_LOW_QUALITY) {
            noise.macro_noise = textureSampleLevel(noise_texture, noise_texture_sampler, tex_coord, 0.0).r;
            noise.micro_noise = 0.0;
            noise.phase_noise = vec2<f32>(0.0);
        } @else {
            let packed_noise = textureSampleLevel(noise_texture, noise_texture_sampler, tex_coord, 0.0);

            noise.macro_noise = packed_noise.r;
            noise.micro_noise = packed_noise.g;
            noise.phase_noise = unpack2x16unorm(instance.seed);
        }
    } @else {
        noise.macro_noise = 0.0;
        noise.micro_noise = 0.0;
        noise.phase_noise = vec2<f32>(0.0);
    }

    return noise;
}
