#[path = "utils/example.rs"]
mod example;

use bevy::prelude::*;
use bevy_camera::primitives::Aabb;
use bevy_color::palettes::tailwind::*;
use bevy_feronia::prelude::*;
use bevy_mesh::PlaneMeshBuilder;
use bevy_pbr::ExtendedMaterial;
use example::*;

fn main() -> AppExit {
    App::new()
        .add_plugins((
            ExamplePlugin,
            // Don't need any of the scatter plugins if we just want to have wind-affected materials,
            // but we do need to add the `WindPlugin` manually.
            //
            // Some features that depend on the `ScatterAssets` won't work automatically e.g.,
            // syncing the wind of the materials with the resource.
            WindPlugin,
            ExtendedWindAffectedPlugin,
        ))
        .add_systems(Startup, setup)
        .run()
}

fn setup(
    mut cmd: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut extended_materials: ResMut<Assets<ExtendedWindAffectedMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mesh_handle = meshes.add(Cuboid::new(0.5, 3.0, 0.5));

    let material_handle = extended_materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: GREEN_500.into(),
            ..default()
        },
        extension: WindAffectedExtension {
            // make it affected by wind
            wind: WindOptions {
                affected: true,
                ..default()
            },
            aabb: Aabb {
                half_extents: Vec3A::new(0.5, 3., 0.5),
                center: Vec3A::new(0.0, 0.0, 0.0),
            },
            // Wind buffer handles default to the shared wind volume.
            ..default()
        },
    });

    cmd.spawn((
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: GRAY_500.into(),
            ..default()
        })),
        Mesh3d(meshes.add(PlaneMeshBuilder::from_length(80.).build())),
    ));

    cmd.spawn((MeshMaterial3d(material_handle), Mesh3d(mesh_handle.clone())));
}
