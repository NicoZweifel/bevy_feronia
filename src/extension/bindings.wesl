import package::extension::material::ExtendedMaterial;

@if(BINDLESS)
@group(3) @binding(101) var<storage> material_uniforms_array:
    array<ExtendedMaterial>;

@if(!BINDLESS)
@group(3) @binding(50) var<uniform> material_uniforms: ExtendedMaterial;
