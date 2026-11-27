#define_import_path bevy_feronia::wind::volume

const WIND_PAGE_SHIFT: u32 = #{WIND_PAGE_SHIFT}u;

// Linearizes a texel cell into a page's `texels`, x fastest.
fn wind_texel_index(cell: vec3<i32>, shift: u32) -> u32 {
    let c = vec3<u32>(cell);
    return c.x | (c.y << shift) | (c.z << (2u * shift));
}
