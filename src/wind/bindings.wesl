import package::wind::wind::{
    BindlessWindIndices,
    Wind,
    WindUniform,
    WindFieldPages,
    WindGlobals,
    WindGlobalsData,
};
import package::wind::volume::{
    WIND_PAGE_NONE,
    WIND_PAGE_SHIFT,
    wind_field_sample_point,
    wind_from_velocity,
    wind_tap_index_offset,
    wind_tap_offset,
    wind_tap_weight,
    wind_texel_address,
};

@if(BINDLESS)
enable wgpu_binding_array;

// Accessors over the wind bindings, one set per binding mode.
@if(BINDLESS)
@group(3) @binding(100) var<storage> wind_affected_material_indices:
    array<BindlessWindIndices>;
@if(BINDLESS)
@group(3) @binding(102) var<storage> wind_globals_array: binding_array<WindGlobalsData>;
@if(BINDLESS)
@group(3) @binding(103) var<storage> wind_field_array: binding_array<WindFieldPages>;
@if(BINDLESS)
@group(3) @binding(104) var<storage> wind_field_previous_array: binding_array<WindFieldPages>;

@if(BINDLESS)
fn wind_globals_of(ix: BindlessWindIndices) -> WindGlobals {
    return wind_globals_array[ix.wind_globals].globals;
}

@if(BINDLESS)
fn wind_page_of(ix: BindlessWindIndices, table_index: u32) -> u32 {
    return wind_globals_array[ix.wind_globals].table[table_index];
}

@if(BINDLESS)
fn wind_field_texel(ix: BindlessWindIndices, previous: bool, i: u32) -> vec2<f32> {
    if previous {
        return unpack2x16float(wind_field_previous_array[ix.wind_field_previous].texels[i]);
    }
    return unpack2x16float(wind_field_array[ix.wind_field].texels[i]);
}

@if(!BINDLESS)
@group(3) @binding(51) var<storage, read> wind_field: WindFieldPages;
@if(!BINDLESS)
@group(3) @binding(52) var<storage, read> wind_field_previous: WindFieldPages;
@if(!BINDLESS)
@group(3) @binding(53) var<storage, read> wind_globals: WindGlobalsData;

@if(!BINDLESS)
fn wind_globals_of(ix: BindlessWindIndices) -> WindGlobals {
    return wind_globals.globals;
}

@if(!BINDLESS)
fn wind_page_of(ix: BindlessWindIndices, table_index: u32) -> u32 {
    return wind_globals.table[table_index];
}

@if(!BINDLESS)
fn wind_field_texel(ix: BindlessWindIndices, previous: bool, i: u32) -> vec2<f32> {
    if previous {
        return unpack2x16float(wind_field_previous.texels[i]);
    }
    return unpack2x16float(wind_field.texels[i]);
}

// Binding slots for non-bindless callers, where they are unused.
fn wind_no_indices() -> BindlessWindIndices {
    var ix: BindlessWindIndices;
    return ix;
}

// One field texel; chunks without a page read the ambient wind.
fn wind_tap(ix: BindlessWindIndices, g: WindGlobals, previous: bool, texel: vec3<i32>) -> vec2<f32> {
    let a = wind_texel_address(texel, g);
    if a.table_index < 0 {
        return g.ambient_velocity;
    }

    let page = wind_page_of(ix, u32(a.table_index));
    if page == WIND_PAGE_NONE {
        return g.ambient_velocity;
    }

    return wind_field_texel(ix, previous, (page << (3u * WIND_PAGE_SHIFT)) + a.texel_index);
}

// Trilinear sample of the field, seamless across chunk borders.
// TODO: store pages in a 3D texture atlas with a one-texel border, so this is a
// single hardware-filtered fetch instead of eight loads.
fn sample_wind_field(
    ix: BindlessWindIndices,
    g: WindGlobals,
    previous: bool,
    world_pos: vec3<f32>,
) -> vec2<f32> {
    let p = wind_field_sample_point(world_pos, g);
    let last = (1 << WIND_PAGE_SHIFT) - 1;
    var v = vec2<f32>(0.0);

    // Fast path: all eight taps in one page.
    if all((p.base & vec3<i32>(last)) < vec3<i32>(last)) {
        let a = wind_texel_address(p.base, g);
        var page = WIND_PAGE_NONE;
        if a.table_index >= 0 {
            page = wind_page_of(ix, u32(a.table_index));
        }
        if page == WIND_PAGE_NONE {
            return g.ambient_velocity;
        }

        let base = (page << (3u * WIND_PAGE_SHIFT)) + a.texel_index;
        for (var k = 0u; k < 8u; k += 1u) {
            let i = base + wind_tap_index_offset(k, WIND_PAGE_SHIFT);
            v += wind_field_texel(ix, previous, i) * wind_tap_weight(k, p.frac);
        }
    } else {
        for (var k = 0u; k < 8u; k += 1u) {
            let tap = wind_tap(ix, g, previous, p.base + wind_tap_offset(k));
            v += tap * wind_tap_weight(k, p.frac);
        }
    }

    return v;
}

// The wind at `world_pos`, from this frame's field or the previous one.
fn resolve_wind(
    p: WindUniform,
    ix: BindlessWindIndices,
    world_pos: vec3<f32>,
    previous: bool,
) -> Wind {
    let g = wind_globals_of(ix);
    @if(WIND_AFFECTED) {
        return wind_from_velocity(p, g, sample_wind_field(ix, g, previous, world_pos));
    } @else {
        return wind_from_velocity(p, g, vec2<f32>(0.0));
    }
}
