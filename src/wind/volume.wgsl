#define_import_path bevy_feronia::wind::volume

#import bevy_feronia::wind::{Wind, WindUniform, WindGlobals}

const WIND_PAGE_SHIFT: u32 = #{WIND_PAGE_SHIFT}u;

// Fallback direction where the field is ~zero.
const ZERO_FIELD_DIRECTION: vec2<f32> = vec2<f32>(1.0, 0.0);

// Page-table entry for a chunk that has no page.
const WIND_PAGE_NONE: u32 = 0xffffffffu;

// Lower-corner texel and trilinear weights of one field sample.
struct FieldSamplePoint {
    base: vec3<i32>,
    frac: vec3<f32>,
};

fn wind_field_sample_point(world_pos: vec3<f32>, g: WindGlobals) -> FieldSamplePoint {
    let c = world_pos * g.inv_texel_size - 0.5;
    let base = floor(c);

    var p: FieldSamplePoint;
    p.base = vec3<i32>(base);
    p.frac = c - base;
    return p;
}

// Offset of tap `k` (0..8) from the sample's lower corner: x fastest, then y, then z.
fn wind_tap_offset(k: u32) -> vec3<i32> {
    return vec3<i32>(vec3<u32>(k & 1u, (k >> 1u) & 1u, (k >> 2u) & 1u));
}

// Where one texel of the field lives: the page-table cell of its chunk
// (negative outside the region) and its index within that chunk's page.
struct TexelAddress {
    table_index: i32,
    texel_index: u32,
};

fn wind_texel_address(texel: vec3<i32>, g: WindGlobals) -> TexelAddress {
    // An arithmetic shift floors, so negative texels land in the chunk below.
    let chunk = texel >> vec3<u32>(WIND_PAGE_SHIFT);
    let local = texel & vec3<i32>((1 << WIND_PAGE_SHIFT) - 1);
    let cell = chunk - g.region_origin;
    let size = vec3<i32>(g.region_size);
    let inside = all(cell >= vec3<i32>(0)) && all(cell < size);

    var a: TexelAddress;
    a.texel_index = wind_texel_index(local, WIND_PAGE_SHIFT);
    a.table_index = select(-1, cell.x + cell.y * size.x + cell.z * size.x * size.y, inside);
    return a;
}

// Linearizes a texel cell into a page's `texels`, x fastest.
fn wind_texel_index(cell: vec3<i32>, shift: u32) -> u32 {
    let c = vec3<u32>(cell);
    return c.x | (c.y << shift) | (c.z << (2u * shift));
}

// Index offset of tap `k` from the lower corner, for taps within one page.
fn wind_tap_index_offset(k: u32, shift: u32) -> u32 {
    let o = vec3<u32>(wind_tap_offset(k));
    return o.x | (o.y << shift) | (o.z << (2u * shift));
}

// Trilinear weight of tap `k`.
fn wind_tap_weight(k: u32, frac: vec3<f32>) -> f32 {
    let w = mix(1.0 - frac, frac, vec3<f32>(wind_tap_offset(k)));
    return w.x * w.y * w.z;
}

// Wind from the material tuning and a sampled `xz` field velocity (m/s).
fn wind_from_velocity(p: WindUniform, g: WindGlobals, velocity: vec2<f32>) -> Wind {
    let magnitude = length(velocity);

    var wind: Wind;
    wind.direction = select(ZERO_FIELD_DIRECTION, velocity / magnitude, magnitude > 1e-5);
    wind.strength = magnitude * p.strength;
    wind.s_curve_speed = p.s_curve_speed;
    wind.s_curve_frequency = p.s_curve_frequency;
    wind.bop_speed = p.bop_speed;
    wind.aabb_min = p.aabb_min;
    wind.aabb_max = p.aabb_max;

    // Amplitudes scale with local wind speed; speeds don't, since a varying
    // speed shifts the oscillator phase and makes blade tips shudder.
    let intensity = magnitude / g.reference_speed;
    let amplitude = max(intensity, 2.0 * intensity - 1.0);
    wind.s_curve_strength = p.s_curve_strength * amplitude;
    wind.bop_strength = p.bop_strength * amplitude;
    // Twist follows the gust's sign relative to the ambient wind.
    let with_ambient = dot(velocity, g.ambient_velocity) >= 0.0;
    wind.twist_strength = p.twist_strength * intensity * select(-1.0, 1.0, with_ambient);

    return wind;
}

// Per-entity seed hashed from its position, for meshes without an instance seed.
fn wind_entity_seed(origin: vec3<f32>) -> u32 {
    var h = bitcast<u32>(origin.x) * 0x9e3779b1u;
    h ^= bitcast<u32>(origin.y) * 0x85ebca77u;
    h ^= bitcast<u32>(origin.z) * 0xc2b2ae3du;
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    return h;
}
