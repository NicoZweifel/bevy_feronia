#define_import_path bevy_feronia::extension::material

#import bevy_feronia::wind::WindUniform

struct ExtendedMaterial {
    wind: WindUniform,
    sss_scale: f32,
    sss_intensity: f32,
};
