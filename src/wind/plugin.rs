use super::render::*;
use super::systems::*;
use crate::prelude::*;

use bevy_app::{App, Plugin, PostUpdate, Startup, Update};
use bevy_asset::{Assets, embedded_asset};
use bevy_camera::visibility::VisibilitySystems;
use bevy_ecs::prelude::*;
use bevy_pbr::StandardMaterial;
use bevy_render::{
    GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
    extract_resource::ExtractResourcePlugin,
    renderer::{RenderGraph, RenderGraphSystems},
};
use bevy_shader::{ShaderDefVal, ShaderSettings, load_shader_library};
use bevy_transform::TransformSystems;
use std::fmt::Debug;
use std::marker::PhantomData;

pub struct WindPlugin;

/// `Startup` set in which the wind resources ([`WindNoiseTexture`], [`WindVolume`],
/// [`WindChunks`]) are created. Order against it to read them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct WindSetup;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "types.wgsl");
        load_shader_library!(app, "wind.wgsl");
        load_shader_library!(app, "bindings.wgsl");
        load_shader_library!(app, "volume.wgsl", |settings| *settings = ShaderSettings {
            shader_defs: vec![ShaderDefVal::UInt(
                "WIND_PAGE_SHIFT".into(),
                WIND_PAGE_SHIFT
            )],
        });
        load_shader_library!(app, "displace.wgsl");
        load_shader_library!(app, "forward_sss_io.wgsl");

        embedded_asset!(app, "volume_compute.wgsl");

        app.register_type::<GlobalAmbientWind>()
            .register_type::<WindFocusSettings>()
            .register_type::<WindFocus>()
            .register_type::<WindCulling>()
            .init_resource::<GlobalAmbientWind>()
            .init_resource::<WindFocusSettings>()
            .configure_sets(Startup, WindSetup)
            .add_systems(
                Startup,
                (setup_wind_texture, setup_wind_volume, setup_wind_globals)
                    .chain()
                    .in_set(WindSetup),
            )
            // After this frame's transforms and camera frustums are updated.
            .add_systems(
                PostUpdate,
                update_wind_chunks
                    .after(TransformSystems::Propagate)
                    .after(VisibilitySystems::UpdateFrusta)
                    .run_if(resource_exists::<WindChunks>),
            );
    }

    fn finish(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_none() {
            return;
        }

        app.add_plugins((
            ExtractResourcePlugin::<GlobalAmbientWind>::default(),
            ExtractResourcePlugin::<WindVolume>::default(),
            ExtractResourcePlugin::<WindNoiseTexture>::default(),
            ExtractResourcePlugin::<WindChunks>::default(),
        ));

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };

        render_app
            .init_gpu_resource::<WindVolumeMeta>()
            .init_gpu_resource::<WindPagesGpu>()
            .add_systems(RenderStartup, init_wind_volume_pipeline)
            .add_systems(
                Render,
                (
                    prepare_wind_volume_uniform.in_set(RenderSystems::PrepareResources),
                    prepare_wind_pages.in_set(RenderSystems::PrepareResources),
                    prepare_wind_volume_bind_group.in_set(RenderSystems::PrepareBindGroups),
                )
                    .run_if(resource_exists::<WindVolume>.and_then(resource_exists::<WindChunks>)),
            )
            .add_systems(
                RenderGraph,
                dispatch_wind_volume
                    .in_set(RenderGraphSystems::Begin)
                    .run_if(
                        resource_exists::<WindVolumePipeline>
                            .and_then(resource_exists::<WindVolumeBindGroup>),
                    ),
            );
    }
}

pub struct ScatterMaterialPlugin<T = StandardMaterial>
where
    T: ScatterMaterial,
{
    pub _marker: PhantomData<T>,
}

impl<T> Default for ScatterMaterialPlugin<T>
where
    T: ScatterMaterial,
{
    fn default() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<T> ScatterMaterialPlugin<T>
where
    T: ScatterMaterial,
{
    pub fn new() -> Self {
        Self::default()
    }
}

impl<T> Plugin for ScatterMaterialPlugin<T>
where
    T: ScatterMaterial,
{
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (update_materials::<T>.run_if(
                material_options_changed
                    .and_then(resource_exists::<Assets<ScatterAsset<T>>>)
                    .and_then(resource_exists::<ScatterAssetManager<T>>),
            ),),
        );
    }
}

// TODO granular updates && updating base color / properties (unlit)
fn material_options_changed(
    q_layer_changed: Query<(), MaterialChangedFilter>,
    q_root_changed: Query<(), (With<ScatterRoot>, MaterialChangedFilter)>,
) -> bool {
    !q_layer_changed.is_empty() || !q_root_changed.is_empty()
}
