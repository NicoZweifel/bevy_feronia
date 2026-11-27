use super::systems::*;
use crate::prelude::*;

use bevy_app::{App, Plugin, PostUpdate, Startup, Update};
use bevy_asset::Assets;
use bevy_ecs::prelude::*;
use bevy_pbr::StandardMaterial;
use bevy_shader::load_shader_library;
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
        load_shader_library!(app, "noise.wgsl");
        load_shader_library!(app, "displace.wgsl");
        load_shader_library!(app, "forward_sss_io.wgsl");

        app.register_type::<GlobalAmbientWind>()
            .register_type::<WindFocusSettings>()
            .register_type::<WindFocus>()
            .init_resource::<GlobalAmbientWind>()
            .init_resource::<WindFocusSettings>()
            .configure_sets(Startup, WindSetup)
            .add_systems(
                Startup,
                (setup_wind_texture, setup_wind_volume, setup_wind_globals)
                    .chain()
                    .in_set(WindSetup),
            )
            // After transforms update, so the focus is this frame's.
            .add_systems(
                PostUpdate,
                update_wind_chunks
                    .after(TransformSystems::Propagate)
                    .run_if(resource_exists::<WindChunks>),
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
