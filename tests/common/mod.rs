use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::app::{App, AppExit, ScheduleRunnerPlugin};
use bevy::asset::{AssetPlugin, Assets, Handle, RenderAssetUsages};
use bevy::camera::{Camera, Camera3d, ClearColorConfig, Hdr, ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::prelude::*;
use bevy::image::Image;
use bevy::light::{DirectionalLight, DirectionalLightShadowMap};
use bevy::prelude::{ClearColor, Color, DefaultPlugins, Msaa, PluginGroup, Transform, Vec3};
use bevy::render::render_resource::{
    Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages,
};
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::{Render, RenderApp, RenderPlugin, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::utils::default;
use bevy::window::{ExitCondition, WindowPlugin};
use bevy::winit::WinitPlugin;
use bevy_eidolon::prepass::CullComputeCamera;
use bevy_feronia::prelude::Center;
use image::{Rgb, RgbImage};

pub struct SnapshotConfig {
    pub name: &'static str,
    pub size: (u32, u32),
    pub warmup_frames: u32,
    pub timeout: Duration,
    pub max_mean_flip: f32,
    pub max_p995_flip: f32,
    pub camera_transform: Transform,
    pub clear_color: Color,
}

impl SnapshotConfig {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            size: (640, 360),
            warmup_frames: 6,
            timeout: Duration::from_secs(60),
            max_mean_flip: 0.015,
            max_p995_flip: 0.25,
            camera_transform: Transform::from_xyz(-16.0, 12.0, 16.0)
                .looking_at(Vec3::ZERO, Vec3::Y),
            clear_color: Color::srgb(0.10, 0.12, 0.16),
        }
    }
}

#[derive(Resource)]
pub struct SnapshotReadiness {
    pub ready: bool,
}

impl Default for SnapshotReadiness {
    fn default() -> Self {
        Self { ready: true }
    }
}

#[derive(Resource, Clone)]
struct PipelineState {
    waiting: Arc<AtomicUsize>,
    render_frames: Arc<AtomicUsize>,
}

#[derive(Resource)]
struct SnapshotDriver {
    target: Handle<Image>,
    warmup_frames: u32,
    timeout: Duration,
    started_at: Instant,
    ready_frames: u32,
    requested: bool,
    pipeline_state: PipelineState,
    output: Arc<Mutex<Option<RgbImage>>>,
}

pub fn run_snapshot_test(config: SnapshotConfig, configure: impl FnOnce(&mut App)) {
    let actual = capture_headless(&config, configure);
    assert_non_uniform(config.name, &actual);
    assert_snapshot(&config, &actual);
}

fn capture_headless(config: &SnapshotConfig, configure: impl FnOnce(&mut App)) -> RgbImage {
    let output: Arc<Mutex<Option<RgbImage>>> = Arc::new(Mutex::new(None));
    let pipeline_state = PipelineState {
        waiting: Arc::new(AtomicUsize::new(usize::MAX)),
        render_frames: Arc::new(AtomicUsize::new(0)),
    };

    let mut app = App::new();
    app.insert_resource(DirectionalLightShadowMap { size: 2048 })
        .insert_resource(ClearColor(config.clear_color))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .init_resource::<SnapshotReadiness>()
        .add_plugins(
            DefaultPlugins
                .build()
                .disable::<WinitPlugin>()
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(WgpuSettings::default())),
                    ..default()
                }),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));

    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.insert_resource(pipeline_state.clone());
        render_app.add_systems(
            Render,
            track_pipeline_readiness.in_set(RenderSystems::Cleanup),
        );
    }

    let target_handle = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let mut image = Image::new_fill(
            Extent3d {
                width: config.size.0,
                height: config.size.1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_DST
            | TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::COPY_SRC;
        images.add(image)
    };

    app.insert_resource(SnapshotDriver {
        target: target_handle.clone(),
        warmup_frames: config.warmup_frames,
        timeout: config.timeout,
        started_at: Instant::now(),
        ready_frames: 0,
        requested: false,
        pipeline_state,
        output: Arc::clone(&output),
    });

    let camera_transform = config.camera_transform;
    let clear_color = config.clear_color;
    app.add_systems(bevy::app::Startup, move |mut cmd: Commands| {
        cmd.spawn((
            Center,
            CullComputeCamera,
            Camera {
                clear_color: ClearColorConfig::Custom(clear_color),
                ..default()
            },
            RenderTarget::Image(ImageRenderTarget::from(target_handle.clone())),
            Hdr,
            Msaa::Off,
            Camera3d::default(),
            Tonemapping::TonyMcMapface,
            DebandDither::Disabled,
            camera_transform,
        ));

        cmd.spawn((
            DirectionalLight {
                illuminance: 10_000.0,
                shadow_maps_enabled: true,
                color: Color::srgb(1.0, 0.98, 0.95),
                ..default()
            },
            Transform::from_xyz(-8.0, 14.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    });

    app.add_systems(bevy::app::Update, drive_snapshot_capture);
    configure(&mut app);
    app.run();

    output
        .lock()
        .expect("snapshot output lock poisoned")
        .take()
        .unwrap_or_else(|| {
            panic!(
                "Snapshot '{}' exited without capturing an image (timed out after {:?})",
                config.name, config.timeout
            )
        })
}

fn track_pipeline_readiness(pipeline_cache: Res<PipelineCache>, state: Res<PipelineState>) {
    state.waiting.store(
        pipeline_cache.waiting_pipelines().count(),
        Ordering::Relaxed,
    );
    state.render_frames.fetch_add(1, Ordering::Relaxed);
}

fn drive_snapshot_capture(
    mut cmd: Commands,
    mut driver: ResMut<SnapshotDriver>,
    readiness: Res<SnapshotReadiness>,
    mut exit: MessageWriter<AppExit>,
) {
    if driver.started_at.elapsed() > driver.timeout {
        exit.write(AppExit::error());
        return;
    }
    if driver.requested {
        std::thread::sleep(Duration::from_millis(5));
        return;
    }

    let render_frames = driver.pipeline_state.render_frames.load(Ordering::Relaxed);
    let waiting_pipelines = driver.pipeline_state.waiting.load(Ordering::Relaxed);

    if !readiness.ready || render_frames < 2 || waiting_pipelines > 0 {
        driver.ready_frames = 0;
        std::thread::sleep(Duration::from_millis(10));
        return;
    }

    driver.ready_frames += 1;
    if driver.ready_frames < driver.warmup_frames {
        return;
    }

    driver.requested = true;
    let output = Arc::clone(&driver.output);
    cmd.spawn(Screenshot::image(driver.target.clone())).observe(
        move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            let rgb = captured
                .image
                .clone()
                .try_into_dynamic()
                .expect("captured screenshot image must be convertible to DynamicImage")
                .to_rgb8();
            *output.lock().expect("snapshot output lock poisoned") = Some(rgb);
            exit.write(AppExit::Success);
        },
    );
}

fn assert_non_uniform(name: &str, image: &RgbImage) {
    let first = *image
        .pixels()
        .next()
        .expect("snapshot image must not be empty");
    assert!(
        image.pixels().any(|&p| p != first),
        "Snapshot '{name}' rendered a uniform frame ({first:?}); scene likely did not draw"
    );
}

fn snapshot_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")
}

fn diff_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/snapshot-diffs")
        .join(name)
}

fn should_update_snapshots() -> bool {
    matches!(
        std::env::var("UPDATE_SNAPSHOTS").as_deref(),
        Ok("1") | Ok("true") | Ok("yes")
    )
}

fn assert_snapshot(config: &SnapshotConfig, actual: &RgbImage) {
    let baseline_path = snapshot_dir().join(format!("{}.png", config.name));

    if should_update_snapshots() {
        std::fs::create_dir_all(snapshot_dir()).expect("create tests/snapshots dir");
        actual
            .save(&baseline_path)
            .unwrap_or_else(|e| panic!("failed to save snapshot {}: {e}", baseline_path.display()));
        return;
    }

    if !baseline_path.exists() {
        let out_dir = diff_dir(config.name);
        std::fs::create_dir_all(&out_dir).expect("create snapshot diff dir");
        let actual_path = out_dir.join("actual.png");
        actual.save(&actual_path).expect("save actual.png");
        panic!(
            "Missing snapshot baseline at {}.\nSaved output to {}.\nRun `cargo make snapshots-update` to create baselines.",
            baseline_path.display(),
            actual_path.display(),
        );
    }

    let expected = image::open(&baseline_path)
        .unwrap_or_else(|e| panic!("failed to open baseline {}: {e}", baseline_path.display()))
        .into_rgb8();

    if expected.dimensions() != actual.dimensions() {
        let out_dir = diff_dir(config.name);
        std::fs::create_dir_all(&out_dir).expect("create snapshot diff dir");
        actual
            .save(out_dir.join("actual.png"))
            .expect("save actual.png");
        panic!(
            "Snapshot '{}' dimensions changed: expected {:?}, got {:?}. Saved output to {}",
            config.name,
            expected.dimensions(),
            actual.dimensions(),
            out_dir.display(),
        );
    }

    let (w, h) = expected.dimensions();
    let expected_flip = nv_flip::FlipImageRgb8::with_data(w, h, expected.as_raw());
    let actual_flip = nv_flip::FlipImageRgb8::with_data(w, h, actual.as_raw());
    let error_map = nv_flip::flip(
        expected_flip,
        actual_flip,
        nv_flip::DEFAULT_PIXELS_PER_DEGREE,
    );
    let mut pool = nv_flip::FlipPool::from_image(&error_map);

    let mean_flip = pool.mean();
    let p995_flip = pool.get_percentile(0.995, false);
    let max_flip = pool.max_value();

    if mean_flip > config.max_mean_flip || p995_flip > config.max_p995_flip {
        let out_dir = diff_dir(config.name);
        std::fs::create_dir_all(&out_dir).expect("create snapshot diff dir");
        let magma = error_map.apply_color_lut(&nv_flip::magma_lut());
        let diff_img = RgbImage::from_raw(magma.width(), magma.height(), magma.to_vec())
            .expect("FLIP magma buffer dimensions must match");
        let side_by_side = compose_side_by_side(&expected, actual, &diff_img);

        actual
            .save(out_dir.join("actual.png"))
            .expect("save actual.png");
        side_by_side
            .save(out_dir.join("side_by_side.png"))
            .expect("save side_by_side.png");

        panic!(
            "Snapshot '{}' failed FLIP visual diff!\n  mean FLIP:   {mean_flip:.5} (max {:.5})\n  p99.5 FLIP:  {p995_flip:.5} (max {:.5})\n  max FLIP:    {max_flip:.5}\n  artifacts:   {}\nRun `cargo make snapshots-update` if this visual change is intentional.",
            config.name,
            config.max_mean_flip,
            config.max_p995_flip,
            out_dir.display(),
        );
    }
}

fn compose_side_by_side(expected: &RgbImage, actual: &RgbImage, diff: &RgbImage) -> RgbImage {
    let (w, h) = expected.dimensions();
    let gap = 4;
    let mut out = RgbImage::from_pixel(w * 3 + gap * 2, h, Rgb([40, 40, 40]));
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(x, y, *expected.get_pixel(x, y));
            out.put_pixel(w + gap + x, y, *actual.get_pixel(x, y));
            out.put_pixel((w + gap) * 2 + x, y, *diff.get_pixel(x, y));
        }
    }
    out
}
