use crate::prelude::*;

use noise::{NoiseFn, Perlin};
use std::f64::consts::PI;

use bevy_asset::Assets;
use bevy_asset::RenderAssetUsages;
use bevy_camera::prelude::{Camera, Camera3d};
use bevy_camera::primitives::Frustum;
use bevy_ecs::prelude::*;
use bevy_image::*;
use bevy_math::IVec3;
use bevy_render::render_resource::{Extent3d, TextureDimension, TextureFormat, encase};
use bevy_render::storage::ShaderBuffer;
use bevy_transform::components::GlobalTransform;
use bevy_utils::default;
use half::f16;

pub fn update_materials<T>(
    mut materials: ResMut<Assets<T>>,
    mut scatter_assets: ResMut<Assets<ScatterAsset<T>>>,
    q_layer: Query<
        (&ScatterLayerOf, MaterialOptionData),
        (With<ScatterLayer>, With<ScatterLayerType<T>>),
    >,
    q_root: Query<MaterialOptionData, With<ScatterRoot>>,
    scatter_asset_manager: Res<ScatterAssetManager<T>>,
) where
    T: ScatterMaterial,
{
    for (asset, material_options, root_material_options) in scatter_assets
        .iter_mut()
        .filter(|(_, asset)| !asset.properties.options.general.controlled)
        .filter_map(|(id, asset)| {
            let layer = scatter_asset_manager.asset_to_layer.get(&id)?;

            let (root, material_options) = q_layer
                .get(*layer)
                .map_err(|e| {
                    #[cfg(feature = "trace")]
                    tracing::error!("ScatterLayer not found! {e}")
                })
                .ok()?;

            let root_data = q_root
                .get(**root)
                .map_err(|e| {
                    #[cfg(feature = "trace")]
                    tracing::error!("ScatterRoot not found! {e}");
                })
                .ok()?;

            Some((asset, material_options, root_data))
        })
    {
        let wind = WindOptions::from_data(&root_material_options).with_data(&material_options);
        let options = ScatterMaterialOptions::from(root_material_options).with(material_options);

        asset.properties.wind = wind;
        asset.properties.options = options;

        for part in &asset.parts {
            let Some(mut material) = materials.get_mut(&part.h_material) else {
                #[cfg(feature = "trace")]
                tracing::warn!("Material not found!");
                continue;
            };

            T::update_material(&mut *material, wind, asset.properties.options.clone());
        }
    }
}

/// Sets up a Wind texture with Toroidal mapping for seamless 2D noise.
pub(super) fn setup_wind_texture(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let texture_size = 512;
    let mut image_buffer = Vec::with_capacity((texture_size * texture_size * 2 * 2) as usize);

    let macro_perlin = Perlin::new(1);
    let micro_perlin = Perlin::new(2);

    let macro_scale = 5.0 / (2.0 * PI);
    let micro_scale = 20.0 / (2.0 * PI);

    // Sums of squares of the signed octaves, for the fallback wind speed.
    let mut macro_sq = 0.0_f64;
    let mut micro_sq = 0.0_f64;

    for y in 0..texture_size {
        for x in 0..texture_size {
            let u = x as f64 / texture_size as f64;
            let v = y as f64 / texture_size as f64;

            // map x/y to angles, then to 4D coordinates (nx, ny, nz, nw)
            // macro
            let nx = (u * 2.0 * PI).cos() * macro_scale;
            let ny = (u * 2.0 * PI).sin() * macro_scale;
            let nz = (v * 2.0 * PI).cos() * macro_scale;
            let nw = (v * 2.0 * PI).sin() * macro_scale;

            let macro_noise_value = macro_perlin.get([nx, ny, nz, nw]);

            //  micro
            let mx = (u * 2.0 * PI).cos() * micro_scale;
            let my = (u * 2.0 * PI).sin() * micro_scale;
            let mz = (v * 2.0 * PI).cos() * micro_scale;
            let mw = (v * 2.0 * PI).sin() * micro_scale;

            let micro_noise_value = micro_perlin.get([mx, my, mz, mw]);

            macro_sq += macro_noise_value * macro_noise_value;
            micro_sq += micro_noise_value * micro_noise_value;

            // normalize
            let macro_val = (macro_noise_value * 0.5 + 0.5) as f32;
            let micro_val = (micro_noise_value * 0.5 + 0.5) as f32;

            image_buffer.extend_from_slice(&f16::from_f32(macro_val).to_le_bytes());
            image_buffer.extend_from_slice(&f16::from_f32(micro_val).to_le_bytes());
        }
    }

    let mut wind_image = Image::new(
        Extent3d {
            width: texture_size,
            height: texture_size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        image_buffer,
        TextureFormat::Rg16Float,
        RenderAssetUsages::RENDER_WORLD,
    );

    let sampler_descriptor = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("Wind Noise Sampler".into()),
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });

    wind_image.sampler = sampler_descriptor;

    let handle = images.add(wind_image);
    let texel_count = f64::from(texture_size * texture_size);
    commands.insert_resource(WindNoiseTexture {
        image: handle,
        macro_rms: (macro_sq / texel_count).sqrt() as f32,
        micro_rms: (micro_sq / texel_count).sqrt() as f32,
    });
}

/// Creates the [`WindVolume`] page pools and [`WindChunks`], sized from [`WindFocusSettings`].
pub(super) fn setup_wind_volume(
    mut commands: Commands,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    settings: Res<WindFocusSettings>,
) {
    let pool_size = u64::from(settings.page_capacity()) * WIND_PAGE_BYTES;
    for handle in [&WIND_FIELD_HANDLE, &WIND_FIELD_PREVIOUS_HANDLE] {
        let pool = ShaderBuffer::with_size(pool_size, RenderAssetUsages::RENDER_WORLD);
        buffers.insert(handle, pool).unwrap();
    }

    commands.insert_resource(WindVolume { texel_size: 1.0 });
    commands.insert_resource(WindChunks::new(&settings));
}

/// Creates the shared [`WindGlobalsData`] buffer at [`WIND_GLOBALS_HANDLE`]. Its
/// contents are rewritten in the render world each frame; this only sizes it
/// and gives it a valid initial state.
pub(super) fn setup_wind_globals(
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    volume: Res<WindVolume>,
    chunks: Res<WindChunks>,
    wind: Res<GlobalAmbientWind>,
    noise: Res<WindNoiseTexture>,
) {
    let data = WindGlobalsData::new(&volume, &chunks, &wind, &noise);
    let mut bytes = encase::StorageBuffer::new(Vec::<u8>::new());
    bytes.write(&data).unwrap();
    let buffer = ShaderBuffer::new(bytes.into_inner(), RenderAssetUsages::default());
    buffers.insert(&WIND_GLOBALS_HANDLE, buffer).unwrap();
}

/// Streams chunks around the [`WindFocus`] (or the first active 3D camera).
/// When every active camera has [`WindCulling`], chunks none of them see get
/// no page.
pub fn update_wind_chunks(
    mut chunks: ResMut<WindChunks>,
    volume: Res<WindVolume>,
    q_focus: Query<&GlobalTransform, With<WindFocus>>,
    q_cameras: Query<(&Camera, &GlobalTransform, &Frustum, Option<&WindCulling>), With<Camera3d>>,
) {
    let mut first_camera = None;
    let mut frustums = Vec::new();
    let mut cull = true;
    for (camera, transform, frustum, culling) in &q_cameras {
        if !camera.is_active {
            continue;
        }
        first_camera.get_or_insert(transform);
        match culling {
            Some(culling) => frustums.push((frustum, culling.margin)),
            // This camera sees everything, so nothing can be culled.
            None => cull = false,
        }
    }
    let cull = cull && !frustums.is_empty();

    let Some(focus) = q_focus.iter().next().or(first_camera) else {
        return;
    };

    let in_view = |chunk: IVec3, extra_margin: f32| {
        !cull
            || frustums.iter().any(|(frustum, margin)| {
                let aabb = volume.chunk_aabb(chunk, margin + extra_margin);
                frustum.intersects_obb_identity(&aabb)
            })
    };
    // Kept until half a chunk out of view, so a frustum edge doesn't thrash it.
    let keep_margin = volume.chunk_size() / 2.0;

    let focus_chunk = volume.chunk_of(focus.translation());
    // Avoid flagging the resource changed (and re-extracting it) every frame.
    if chunks.bypass_change_detection().update(
        focus_chunk,
        |chunk| in_view(chunk, 0.0),
        |chunk| in_view(chunk, keep_margin),
    ) {
        chunks.set_changed();
    }
}
