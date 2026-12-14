#[path = "utils/example.rs"]
mod example;

use example::*;

use bevy::prelude::*;
use bevy_color::palettes::tailwind::{BLUE_400, GREEN_400, RED_400};
use bevy_feronia::{
    asset::backend::mesh_material_backend::MeshMaterialAssetBackendPlugin,
    instancing::scatter_layer, prelude::*,
};
use rand::{RngCore, rng};

/// Whether the resident wind chunks are drawn. Toggled with `G`.
#[derive(Resource)]
struct ShowWindChunks(bool);

fn main() -> AppExit {
    App::new()
        // Two chunks around the focus cover the whole field.
        .insert_resource(WindFocusSettings {
            radius: 2,
            ..default()
        })
        .insert_resource(ShowWindChunks(true))
        // Cull wind chunks the camera can't see; `C` toggles it.
        .register_required_components::<Camera3d, WindCulling>()
        .add_plugins((
            ExamplePlugin,
            // This example spawns everything in startup, so we can just use the MeshMaterialAssetBackendPlugin
            MeshMaterialAssetBackendPlugin,
            InstancedWindAffectedScatterPlugin,
        ))
        .add_systems(Startup, setup)
        .insert_state(HeightMapState::Setup)
        .insert_state(ScatterState::Setup)
        .add_systems(
            Update,
            (
                scatter_on_keypress,
                toggle_wind_chunks,
                toggle_wind_culling,
                draw_wind_chunks,
            ),
        )
        .run()
}

fn setup(mut cmd: Commands, assets: Res<AssetServer>) {
    // A 4×4 grid of `landscape_flat.glb` tiles (8.64 m each), centred on the origin.
    for x in 0..4 {
        for z in 0..4 {
            let position = Vec3::new(x as f32 - 1.5, 0., z as f32 - 1.5) * 8.64;
            cmd.spawn(grass_tile(&assets, position));
        }
    }
}

fn grass_tile(assets: &AssetServer, position: Vec3) -> impl Bundle {
    (
        WorldAssetRoot(assets.load("landscape_flat.glb#Scene0")),
        Transform::from_translation(position),
        ScatterRoot::default(),
        children![(
            scatter_layer("Grass Layer"),
            // Scatter Options
            (
                DistributionDensity(100.),
                InstanceScaleRange { min: 1., max: 1.8 },
                InstanceJitter
            ),
            // Material Options
            (
                WindAffected,
                // EdgeCorrection,
                CurveNormals,
                StaticBend,
                AnalyticalNormals,
                PointLights,
                DirectionalLights,
                InstanceColorGradient::new(RED_400, BLUE_400),
                InstanceRotationYaw
            ),
            children![
                (
                    WorldAssetRoot(assets.load("grass.glb#Scene0")),
                    LevelOfDetail(0),
                ),
                (
                    WorldAssetRoot(assets.load("grass_medium_lod.glb#Scene0")),
                    LevelOfDetail(1),
                ),
                (
                    WorldAssetRoot(assets.load("grass_low_lod.glb#Scene0")),
                    LevelOfDetail(2),
                )
            ]
        )],
    )
}

fn scatter_on_keypress(
    mut cmd: Commands,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut world_seed: ResMut<WorldSeed>,
    roots: Query<Entity, With<ScatterRoot>>,
) {
    if !keyboard_input.just_pressed(KeyCode::Space) {
        return;
    };

    **world_seed = rng().next_u64();

    for root in &roots {
        cmd.trigger(Scatter::<InstancedWindAffectedMaterial>::new(root));
    }
}

/// Toggles skipping the simulation of wind chunks the camera can't see.
fn toggle_wind_culling(
    mut cmd: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    cameras: Query<(Entity, Has<WindCulling>), With<Camera3d>>,
) {
    if !keys.just_pressed(KeyCode::KeyC) {
        return;
    }
    for (camera, culled) in &cameras {
        if culled {
            cmd.entity(camera).remove::<WindCulling>();
        } else {
            cmd.entity(camera).insert(WindCulling::default());
        }
    }
}

fn toggle_wind_chunks(keys: Res<ButtonInput<KeyCode>>, mut show: ResMut<ShowWindChunks>) {
    if keys.just_pressed(KeyCode::KeyG) {
        show.0 = !show.0;
    }
}

/// Outlines the resident wind chunks at ground level.
fn draw_wind_chunks(
    mut gizmos: Gizmos,
    show: Res<ShowWindChunks>,
    volume: Option<Res<WindVolume>>,
    chunks: Option<Res<WindChunks>>,
) {
    let (true, Some(volume), Some(chunks)) = (show.0, volume, chunks) else {
        return;
    };

    for chunk in chunks.resident_chunks().filter(|chunk| chunk.y == 0) {
        let aabb = volume.chunk_aabb(chunk, 0.0);
        gizmos.cube(
            Transform::from_translation(aabb.center.into())
                .with_scale(Vec3::from(aabb.half_extents) * 2.0),
            GREEN_400,
        );
    }
}
