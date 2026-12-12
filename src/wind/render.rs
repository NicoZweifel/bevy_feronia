//! Render-world side of the wind field: GPU uploads and the compute pass.

use crate::prelude::*;

use bevy_asset::{AssetServer, load_embedded_asset};
use bevy_derive::{Deref, DerefMut};
use bevy_ecs::prelude::*;
use bevy_math::Vec2;
use bevy_render::{
    render_asset::RenderAssets,
    render_resource::{
        BindGroup, BindGroupEntries, BindGroupLayout, BindGroupLayoutDescriptor,
        BindGroupLayoutEntries, BufferUsages, CachedComputePipelineId, CommandEncoder,
        ComputePassDescriptor, ComputePipelineDescriptor, PipelineCache, RawBufferVec,
        SamplerBindingType, ShaderStages, ShaderType, TextureSampleType, UniformBuffer,
        binding_types::{
            sampler, storage_buffer_read_only_sized, storage_buffer_sized, texture_2d,
            uniform_buffer,
        },
        encase,
    },
    renderer::{RenderContext, RenderDevice, RenderQueue},
    storage::GpuShaderBuffer,
    texture::GpuImage,
};
use bevy_shader::ShaderDefVal;
use bevy_time::Time;

/// Workgroup size of the wind volume compute shader along each axis.
const WORKGROUP_SIZE: u32 = 4;

/// GPU uniform describing the ambient wind the compute pass fills pages with.
#[derive(Clone, Default, ShaderType)]
pub struct GpuWindVolumeUniform {
    /// Ambient wind speed (m/s), before the gust modulation.
    pub ambient_speed: f32,
    /// World-space size of a single texel, in meters.
    pub texel_size: f32,
    /// Normalized ambient direction, for scrolling the gust pattern.
    pub direction: Vec2,
    /// World-space size of the gust pattern.
    pub noise_scale: f32,
    /// How fast gusts travel along the wind direction.
    pub scroll_speed: f32,
    /// Seconds since startup, wrapped, for the scroll offset.
    pub time: f32,
    /// Ambient high-frequency flutter, in m/s.
    pub micro_strength: f32,
}

/// Render-world buffer holding the [`GpuWindVolumeUniform`].
#[derive(Resource, Default, Deref, DerefMut)]
pub struct WindVolumeMeta(pub UniformBuffer<GpuWindVolumeUniform>);

/// The resident pages as the compute pass reads them, plus what to copy.
#[derive(Resource)]
pub struct WindPagesGpu {
    /// One entry per resident page: `xyz` = chunk, `w` = its page index.
    pub entries: RawBufferVec<[i32; 4]>,
    /// Runs of consecutive resident pages, as `(first, count)`, for the history copy.
    pub runs: Vec<(u32, u32)>,
    /// Pages that took a new chunk this frame; their history is reset after the dispatch.
    pub fresh: Vec<u32>,
}

impl Default for WindPagesGpu {
    fn default() -> Self {
        let mut entries = RawBufferVec::new(BufferUsages::STORAGE);
        entries.set_label(Some("wind_pages"));
        Self {
            entries,
            runs: Vec::new(),
            fresh: Vec::new(),
        }
    }
}

#[derive(Resource)]
pub struct WindVolumePipeline {
    pub layout: BindGroupLayout,
    pub pipeline_id: CachedComputePipelineId,
}

#[derive(Resource, Deref, DerefMut)]
pub struct WindVolumeBindGroup(pub BindGroup);

pub fn init_wind_volume_pipeline(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    asset_server: Res<AssetServer>,
) {
    let layout_descriptor = BindGroupLayoutDescriptor::new(
        "wind_volume_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<GpuWindVolumeUniform>(false),
                storage_buffer_sized(false, None),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );

    let pipeline_id = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("wind_volume_pipeline".into()),
        layout: vec![layout_descriptor.clone()],
        immediate_size: 0,
        shader: load_embedded_asset!(asset_server.as_ref(), "volume_compute.wesl"),
        shader_defs: vec![ShaderDefVal::UInt("WORKGROUP_SIZE".into(), WORKGROUP_SIZE)],
        entry_point: Some("main".into()),
        zero_initialize_workgroup_memory: false,
        constants: Vec::new(),
    });

    commands.insert_resource(WindVolumePipeline {
        layout: pipeline_cache.get_bind_group_layout(&layout_descriptor),
        pipeline_id,
    });
}

pub fn prepare_wind_volume_uniform(
    mut meta: ResMut<WindVolumeMeta>,
    wind: Res<GlobalAmbientWind>,
    volume: Res<WindVolume>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    time: Res<Time>,
) {
    meta.set(GpuWindVolumeUniform {
        ambient_speed: wind.strength,
        texel_size: volume.texel_size,
        direction: wind.unit_direction(),
        noise_scale: wind.noise_scale,
        scroll_speed: wind.scroll_speed,
        time: time.elapsed_secs_wrapped(),
        micro_strength: wind.micro_strength,
    });
    meta.write_buffer(&render_device, &render_queue);
}

/// Uploads the resident-page list for the compute pass and the globals buffer
/// for the materials.
pub fn prepare_wind_pages(
    mut pages: ResMut<WindPagesGpu>,
    mut globals_written: Local<bool>,
    wind: Res<GlobalAmbientWind>,
    volume: Res<WindVolume>,
    chunks: Res<WindChunks>,
    noise: Res<WindNoiseTexture>,
    gpu_buffers: Res<RenderAssets<GpuShaderBuffer>>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
) {
    let inputs_changed =
        chunks.is_changed() || wind.is_changed() || volume.is_changed() || noise.is_changed();
    if (inputs_changed || !*globals_written)
        && let Some(gpu) = gpu_buffers.get(&WIND_GLOBALS_HANDLE)
    {
        let data = WindGlobalsData::new(&volume, &chunks, &wind, &noise);
        let mut bytes = encase::StorageBuffer::new(Vec::new());
        if bytes.write(&data).is_ok() && gpu.buffer.size() >= bytes.as_ref().len() as u64 {
            render_queue.write_buffer(&gpu.buffer, 0, bytes.as_ref());
            *globals_written = true;
        }
    }

    if !chunks.is_changed() {
        pages.fresh.clear();
        return;
    }

    let pages = &mut *pages;
    pages.fresh.clone_from(&chunks.fresh);
    pages.entries.clear();
    pages.runs.clear();
    for (page, chunk) in chunks.pages.iter().enumerate() {
        let Some(chunk) = chunk else {
            continue;
        };
        let page = page as u32;
        pages.entries.push([chunk.x, chunk.y, chunk.z, page as i32]);
        match pages.runs.last_mut() {
            Some((first, count)) if *first + *count == page => *count += 1,
            _ => pages.runs.push((page, 1)),
        }
    }
    pages.entries.write_buffer(&render_device, &render_queue);
}

pub fn prepare_wind_volume_bind_group(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    pipeline: Res<WindVolumePipeline>,
    meta: Res<WindVolumeMeta>,
    pages: Res<WindPagesGpu>,
    noise: Res<WindNoiseTexture>,
    gpu_buffers: Res<RenderAssets<GpuShaderBuffer>>,
    gpu_images: Res<RenderAssets<GpuImage>>,
) {
    let (Some(field), Some(noise_image), Some(entries)) = (
        gpu_buffers.get(&WIND_FIELD_HANDLE),
        gpu_images.get(&noise.image),
        pages.entries.binding(),
    ) else {
        return;
    };

    let bind_group = render_device.create_bind_group(
        "wind_volume_bind_group",
        &pipeline.layout,
        &BindGroupEntries::sequential((
            &**meta,
            field.buffer.as_entire_binding(),
            &noise_image.texture_view,
            &noise_image.sampler,
            entries,
        )),
    );

    commands.insert_resource(WindVolumeBindGroup(bind_group));
}

pub fn dispatch_wind_volume(
    mut render_context: RenderContext,
    pipeline: Res<WindVolumePipeline>,
    pipeline_cache: Res<PipelineCache>,
    bind_group: Res<WindVolumeBindGroup>,
    pages: Res<WindPagesGpu>,
    gpu_buffers: Res<RenderAssets<GpuShaderBuffer>>,
) {
    let Some(compute_pipeline) = pipeline_cache.get_compute_pipeline(pipeline.pipeline_id) else {
        return;
    };
    let (Some(current), Some(previous)) = (
        gpu_buffers.get(&WIND_FIELD_HANDLE),
        gpu_buffers.get(&WIND_FIELD_PREVIOUS_HANDLE),
    ) else {
        return;
    };
    let resident = pages.entries.len() as u32;
    if resident == 0 {
        return;
    }

    let encoder = render_context.command_encoder();
    let copy_pages = |encoder: &mut CommandEncoder, first: u32, count: u32| {
        let offset = u64::from(first) * WIND_PAGE_BYTES;
        let size = u64::from(count) * WIND_PAGE_BYTES;
        encoder.copy_buffer_to_buffer(&current.buffer, offset, &previous.buffer, offset, size);
    };

    // Keep last frame's field for motion vectors.
    for &(first, count) in &pages.runs {
        copy_pages(encoder, first, count);
    }

    {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("wind_volume_pass"),
            timestamp_writes: None,
        });

        pass.set_pipeline(compute_pipeline);
        pass.set_bind_group(0, &**bind_group, &[]);

        let workgroups = WIND_VOLUME_RESOLUTION / WORKGROUP_SIZE;
        pass.dispatch_workgroups(workgroups, workgroups, workgroups * resident);
    }

    // Fresh pages have no history; reuse this frame's field.
    for &page in &pages.fresh {
        copy_pages(encoder, page, 1);
    }
}
