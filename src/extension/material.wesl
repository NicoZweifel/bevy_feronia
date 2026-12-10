import package::wind::wind::Wind;

struct ExtendedMaterial {
    current: Wind,
    previous: Wind, 
    sss_scale: f32,
    sss_intensity: f32,
};
