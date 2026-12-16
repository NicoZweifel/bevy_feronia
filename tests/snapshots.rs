#![recursion_limit = "256"]

mod common;

use std::sync::Arc;

use bevy::prelude::*;
use bevy_camera::primitives::Aabb;
use bevy_camera::visibility::NoAutoAabb;
use bevy_color::palettes::tailwind::*;
use bevy_eidolon::prelude::*;
use bevy_feronia::asset::backend::mesh_material_backend::MeshMaterialAssetBackendPlugin;
use bevy_feronia::instancing::prelude::*;
use bevy_feronia::prelude::*;
use bevy_feronia::{extension, instancing};
use bevy_mesh::{Indices, PlaneMeshBuilder, PrimitiveTopology};
use bevy_pbr::ExtendedMaterial;
use bevy_render::batching::NoAutomaticBatching;

use common::{SnapshotConfig, SnapshotReadiness, run_snapshot_test};

#[test]
fn snapshot_instanced_wind() {
    run_snapshot_test(SnapshotConfig::new("instanced_wind"), |app| {
        app.add_plugins((WindPlugin, InstancedWindAffectedPlugin))
            .add_systems(
                Startup,
                |mut cmd: Commands,
                 mut materials: ResMut<Assets<StandardMaterial>>,
                 mut instanced_materials: ResMut<Assets<InstancedWindAffectedMaterial>>,
                 mut meshes: ResMut<Assets<Mesh>>| {
                    let mesh_handle = meshes.add(create_triangle_with_foliage_uvs());
                    let aabb = Aabb {
                        center: Vec3A::new(0.25, 0.375, 0.0),
                        half_extents: Vec3A::new(0.25, 1.125, 0.0),
                    };

                    cmd.spawn((
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: GRAY_500.into(),
                            ..default()
                        })),
                        Mesh3d(meshes.add(PlaneMeshBuilder::from_length(26.0).build())),
                    ));

                    let options = ScatterMaterialOptions {
                        geometry: GeometryOptions {
                            edge_correction_factor: 1.0,
                            ..default()
                        },
                        lighting: LightingOptions {
                            common: CommonLightingOptions {
                                directional_lights: true,
                                point_lights: true,
                                ambient_occlusion: true,
                                ..default()
                            },
                            blinn_phong: BlinnPhongOptions {
                                specular_power: 32.0,
                                specular_strength: 0.5,
                                translucency: 0.6,
                                light_intensity: 0.0001,
                                ambient_light_intensity: 0.005,
                                diffuse_scaling: 1.0,
                            },
                            ..default()
                        },
                        color: ColorOptions {
                            top_color: Some(RED_400.into()),
                            bottom_color: Some(BLUE_400.into()),
                            base_color: Some(GREEN_400.into()),
                            gradient_start: 0.3,
                            gradient_end: 0.6,
                            tint_factor: 0.5,
                        },
                        bend: StaticBendOptions {
                            strength: 0.5,
                            ..default()
                        },
                        ..default()
                    };

                    let color = options.color.base_color.unwrap_or_default().to_linear();
                    let material_handle = instanced_materials.add(InstancedWindAffectedMaterial {
                        wind: WindOptions {
                            affected: true,
                            ..default()
                        },
                        aabb,
                        options,
                        ..default()
                    });

                    const SIZE: i32 = 8;
                    let instances = (-SIZE..SIZE)
                        .enumerate()
                        .flat_map(|(i, x)| {
                            (-SIZE..SIZE).map(move |z| InstanceData {
                                position: Vec3::new(x as f32 * 1.5, 1.0, z as f32 * 1.5),
                                scale: 3.5,
                                index: (i * 17 + (z + SIZE) as usize) as u32,
                                ..default()
                            })
                        })
                        .collect();

                    cmd.spawn((
                        InstancedMeshMaterial(material_handle),
                        Mesh3d(mesh_handle),
                        InstanceMaterialData {
                            color,
                            visibility_range: [0.0, 0.0, 1000.0, 1000.0].into(),
                            instances: Arc::new(instances),
                        },
                        NoAutomaticBatching,
                        Transform::default(),
                        Visibility::Visible,
                        Aabb {
                            center: Vec3A::ZERO,
                            half_extents: Vec3A::splat(SIZE as f32 * 2.5),
                        },
                        NoAutoAabb,
                    ));
                },
            );
    });
}

#[test]
fn snapshot_extended_wind() {
    run_snapshot_test(SnapshotConfig::new("extended_wind"), |app| {
        app.add_plugins((WindPlugin, ExtendedWindAffectedPlugin))
            .add_systems(
                Startup,
                |mut cmd: Commands,
                 mut materials: ResMut<Assets<StandardMaterial>>,
                 mut extended_materials: ResMut<Assets<ExtendedWindAffectedMaterial>>,
                 mut meshes: ResMut<Assets<Mesh>>| {
                    let mesh_handle = meshes.add(Cuboid::new(0.8, 4.0, 0.8));

                    let material_handle = extended_materials.add(ExtendedMaterial {
                        base: StandardMaterial {
                            base_color: GREEN_500.into(),
                            ..default()
                        },
                        extension: WindAffectedExtension {
                            wind: WindOptions {
                                affected: true,
                                ..default()
                            },
                            aabb: Aabb {
                                half_extents: Vec3A::new(0.4, 2.0, 0.4),
                                center: Vec3A::ZERO,
                            },
                            ..default()
                        },
                    });

                    cmd.spawn((
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: GRAY_500.into(),
                            ..default()
                        })),
                        Mesh3d(meshes.add(PlaneMeshBuilder::from_length(26.0).build())),
                    ));

                    for x in -2..=2 {
                        for z in -2..=2 {
                            cmd.spawn((
                                MeshMaterial3d(material_handle.clone()),
                                Mesh3d(mesh_handle.clone()),
                                Transform::from_xyz(x as f32 * 3.5, 2.0, z as f32 * 3.5),
                            ));
                        }
                    }
                },
            );
    });
}

#[test]
fn snapshot_scatter_extended_procedural() {
    run_snapshot_test(SnapshotConfig::new("scatter_extended_procedural"), |app| {
        app.add_plugins((
            MeshMaterialAssetBackendPlugin,
            ExtendedWindAffectedScatterPlugin,
        ))
        .insert_resource(WorldSeed(42))
        .insert_state(HeightMapState::Setup)
        .insert_state(ScatterState::Setup)
        .add_systems(
            Startup,
            |mut cmd: Commands,
             mut materials: ResMut<Assets<StandardMaterial>>,
             mut meshes: ResMut<Assets<Mesh>>,
             mut readiness: ResMut<SnapshotReadiness>| {
                readiness.ready = false;
                let mesh = meshes.add(Cuboid::new(0.8, 3.5, 0.8));

                cmd.spawn((
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: GRAY_500.into(),
                        ..default()
                    })),
                    Mesh3d(meshes.add(PlaneMeshBuilder::from_length(22.0).build())),
                    ScatterRoot::default(),
                    children![(
                        extension::scatter_layer("Extended Procedural Layer"),
                        DistributionDensity(15.0),
                        InstanceJitterStrength::default(),
                        InstanceScaleRange::default(),
                        InstanceRotationYawRange::default(),
                        WindAffected,
                        children![(
                            Name::new("Procedural Pillar"),
                            MeshMaterial3d(materials.add(StandardMaterial {
                                base_color: EMERALD_500.into(),
                                ..default()
                            })),
                            Mesh3d(mesh),
                            #[cfg(feature = "avian")]
                            avian3d::prelude::Collider::cuboid(0.8, 3.5, 0.8),
                            Transform::from_xyz(0.0, 1.75, 0.0),
                        )],
                    )],
                ));
            },
        )
        .add_systems(
            Update,
            |mut cmd: Commands,
             mut triggered: Local<bool>,
             hm_state: Res<State<HeightMapState>>,
             sc_state: Res<State<ScatterState>>,
             q_root: Query<Entity, With<ScatterRoot>>| {
                if *triggered
                    || *hm_state.get() != HeightMapState::Ready
                    || *sc_state.get() != ScatterState::Ready
                {
                    return;
                }
                if let Ok(root) = q_root.single() {
                    *triggered = true;
                    cmd.trigger(Scatter::<ExtendedWindAffectedMaterial>::new(root));
                }
            },
        )
        .add_observer(
            |_ev: On<ScatterFinished<ExtendedWindAffectedMaterial>>,
             mut readiness: ResMut<SnapshotReadiness>| {
                readiness.ready = true;
            },
        );
    });
}

#[test]
fn snapshot_scatter_instanced_procedural() {
    run_snapshot_test(SnapshotConfig::new("scatter_instanced_procedural"), |app| {
        app.add_plugins((
            MeshMaterialAssetBackendPlugin,
            InstancedWindAffectedScatterPlugin,
        ))
        .insert_resource(WorldSeed(42))
        .insert_state(HeightMapState::Setup)
        .insert_state(ScatterState::Setup)
        .add_systems(
            Startup,
            |mut cmd: Commands,
             mut materials: ResMut<Assets<StandardMaterial>>,
             mut meshes: ResMut<Assets<Mesh>>,
             mut readiness: ResMut<SnapshotReadiness>| {
                readiness.ready = false;
                let blade = meshes.add(create_triangle_with_foliage_uvs());

                cmd.spawn((
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: GRAY_500.into(),
                        ..default()
                    })),
                    Mesh3d(meshes.add(PlaneMeshBuilder::from_length(22.0).build())),
                    ScatterRoot::default(),
                    children![(
                        instancing::scatter_layer("Instanced Procedural Layer"),
                        DistributionDensity(30.0),
                        InstanceScaleRange { min: 2.0, max: 3.5 },
                        InstanceJitter,
                        WindAffected,
                        StaticBend,
                        StandardPbr,
                        Roughness(0.85),
                        InstanceColorGradient::new(AMBER_400, GREEN_600),
                        InstanceRotationYaw,
                        children![(
                            Name::new("Procedural Blade"),
                            MeshMaterial3d(materials.add(StandardMaterial {
                                base_color: GREEN_500.into(),
                                ..default()
                            })),
                            Mesh3d(blade),
                            #[cfg(feature = "avian")]
                            avian3d::prelude::Collider::cuboid(0.5, 0.75, 0.1),
                        )],
                    )],
                ));
            },
        )
        .add_systems(
            Update,
            |mut cmd: Commands,
             mut triggered: Local<bool>,
             hm_state: Res<State<HeightMapState>>,
             sc_state: Res<State<ScatterState>>,
             q_root: Query<Entity, With<ScatterRoot>>| {
                if *triggered
                    || *hm_state.get() != HeightMapState::Ready
                    || *sc_state.get() != ScatterState::Ready
                {
                    return;
                }
                if let Ok(root) = q_root.single() {
                    *triggered = true;
                    cmd.trigger(Scatter::<InstancedWindAffectedMaterial>::new(root));
                }
            },
        )
        .add_observer(
            |_ev: On<ScatterFinished<InstancedWindAffectedMaterial>>,
             mut readiness: ResMut<SnapshotReadiness>| {
                readiness.ready = true;
            },
        );
    });
}

fn create_triangle_with_foliage_uvs() -> Mesh {
    let positions = vec![
        [0.0, -0.25, 0.0],
        [0.25, 0.5, 0.0],
        [0.5, -0.25, 0.0],
        [0.25, -0.25, 0.0],
        [0.125, 0.125, 0.0],
        [0.375, 0.125, 0.0],
    ];
    let uvs = vec![
        [0.0, 1.0],
        [0.5, 0.0],
        [1.0, 1.0],
        [0.5, 1.0],
        [0.25, 0.5],
        [0.75, 0.5],
    ];
    let normals = vec![[0.0, 0.0, 1.0]; 6];
    let indices = Indices::U32(vec![0, 3, 4, 3, 2, 5, 4, 5, 1, 3, 5, 4]);

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, Default::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.generate_tangents().unwrap();
    mesh.insert_indices(indices);
    mesh
}
