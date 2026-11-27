#define_import_path bevy_feronia::wind

struct Wind {
    direction: vec2<f32>,
    strength: f32,
    s_curve_speed: f32,
    s_curve_strength: f32,
    s_curve_frequency: f32,
    bop_speed: f32,
    bop_strength: f32,
    twist_strength: f32,
    aabb_min: vec3<f32>,
    aabb_max: vec3<f32>,
};

// Per-material wind tuning. `strength` scales the sampled wind speed.
struct WindUniform {
    strength: f32,
    s_curve_speed: f32,
    s_curve_strength: f32,
    s_curve_frequency: f32,
    bop_speed: f32,
    bop_strength: f32,
    twist_strength: f32,
    aabb_min: vec3<f32>,
    aabb_max: vec3<f32>,
};

// Shared by every wind-affected material. Outside the page table's region, or in
// a chunk without a page, the field reads `ambient_velocity`.
struct WindGlobals {
    region_origin: vec3<i32>,
    region_size: vec3<u32>,
    inv_texel_size: f32,
    ambient_velocity: vec2<f32>,
    reference_speed: f32,
};

// `WindGlobals` plus the page table: one page index per region cell, x-fastest,
// `0xffffffff` where the chunk is not resident.
struct WindGlobalsData {
    globals: WindGlobals,
    table: array<u32>,
};

// The page pool: `xz` wind velocity (m/s) per texel, as two f16 (`pack2x16float`).
struct WindFieldPages {
    texels: array<u32>,
};

struct BindlessWindIndices {
    material: u32,
    wind_field: u32,
    wind_field_previous: u32,
    wind_globals: u32,
}
