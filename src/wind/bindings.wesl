import package::wind::wind::BindlessWindIndices;

@if(BINDLESS)
@group(3) @binding(100) var<storage> wind_affected_material_indices:
    array<BindlessWindIndices>;

@if(!BINDLESS)
@group(3) @binding(51) var noise_texture: texture_2d<f32>;
@if(!BINDLESS)
@group(3) @binding(52) var noise_texture_sampler: sampler;
