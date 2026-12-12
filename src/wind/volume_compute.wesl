// Fills every resident page of the wind field with the ambient wind and its gusts.

import package::wind::wind::WindFieldPages;
import package::wind::volume::{WIND_PAGE_SHIFT, wind_texel_index};

struct WindVolumeUniform {
    // ambient wind speed (m/s), before the gust modulation
    ambient_speed: f32,
    // world-space size of a single texel, in meters
    texel_size: f32,
    // normalized ambient direction, for scrolling the gust pattern
    direction: vec2<f32>,
    // world-space size of the gust pattern
    noise_scale: f32,
    // how fast gusts travel along the wind direction
    scroll_speed: f32,
    // wrapped seconds since startup
    time: f32,
    // ambient high-frequency flutter, in m/s
    micro_strength: f32,
}

@group(0) @binding(0) var<uniform> wind_volume: WindVolumeUniform;
@group(0) @binding(1) var<storage, read_write> field: WindFieldPages;
@group(0) @binding(2) var noise_texture: texture_2d<f32>;
@group(0) @binding(3) var noise_sampler: sampler;
// One entry per resident page: `xyz` = the chunk it holds, `w` = its page index.
@group(0) @binding(4) var<storage, read> pages: array<vec4<i32>>;

// Dispatched as one resident page per `1 << WIND_PAGE_SHIFT` slab along z.
@compute @workgroup_size(constants::WORKGROUP_SIZE, constants::WORKGROUP_SIZE, constants::WORKGROUP_SIZE)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let shift = WIND_PAGE_SHIFT;
    let entry = pages[gid.z >> shift];
    let page = u32(entry.w);

    let local = vec3<i32>(vec3<u32>(gid.x, gid.y, gid.z & ((1u << shift) - 1u)));
    let texel = (entry.xyz << vec3<u32>(shift)) + local;

    // Sample at the texel centre so the trilinear filter lines up with the grid.
    let world_pos = (vec3<f32>(texel) + 0.5) * wind_volume.texel_size;

    let base_uv = world_pos.xz * wind_volume.noise_scale;
    let scroll = wind_volume.time * wind_volume.scroll_speed * wind_volume.direction;
    let packed = textureSampleLevel(noise_texture, noise_sampler, base_uv + scroll, 0.0);

    let macro_gust = packed.r * 2.0 - 1.0;
    let micro_gust = packed.g * 2.0 - 1.0;

    let speed = wind_volume.ambient_speed * macro_gust
              + wind_volume.micro_strength * micro_gust;
    let velocity = wind_volume.direction * speed;

    let index = (page << (3u * shift)) + wind_texel_index(local, shift);
    field.texels[index] = pack2x16float(velocity);
}
