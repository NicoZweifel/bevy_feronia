use bevy_asset::{Handle, uuid_handle};
use bevy_camera::primitives::Aabb;
use bevy_ecs::prelude::*;
use bevy_image::Image;
use bevy_math::{IVec3, UVec3, Vec2, Vec3, Vec3A};
use bevy_reflect::Reflect;
use bevy_render::storage::ShaderBuffer;
use bevy_render::{RenderApp, extract_resource::ExtractResource};
use half::f16;

/// Tileable 2D gust noise that the compute pass samples. Red holds large gusts,
/// green small flutter; both are stored as 0..1 and remapped to -1..1 when read.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct WindNoiseTexture {
    pub image: Handle<Image>,
    /// Root-mean-square of the signed macro gust over the whole texture.
    pub macro_rms: f32,
    /// Root-mean-square of the signed micro flutter over the whole texture.
    pub micro_rms: f32,
}
impl WindNoiseTexture {
    /// RMS wind speed the compute pass produces for `ambient`. Must match the
    /// gust formula in `volume_compute.wgsl`.
    pub fn typical_speed(&self, ambient: &GlobalAmbientWind) -> f32 {
        let macro_speed = ambient.strength * self.macro_rms;
        let micro_speed = ambient.micro_strength * self.micro_rms;
        (macro_speed * macro_speed + micro_speed * micro_speed).sqrt()
    }
}

/// `log2` of [`WIND_VOLUME_RESOLUTION`].
pub const WIND_PAGE_SHIFT: u32 = 4;

/// Resolution of a wind chunk along each axis, in texels. A power of two by
/// construction, so the shaders can split texel coordinates with shifts and masks.
pub const WIND_VOLUME_RESOLUTION: u32 = 1 << WIND_PAGE_SHIFT;

/// Bytes of one texel: the `xz` wind velocity as two f16.
const WIND_TEXEL_BYTES: u64 = size_of::<[f16; 2]>() as u64;

/// Bytes of one page: [`WIND_VOLUME_RESOLUTION`]³ texels.
pub const WIND_PAGE_BYTES: u64 = (WIND_VOLUME_RESOLUTION as u64).pow(3) * WIND_TEXEL_BYTES;

/// Page-table entry for a chunk that has no page.
pub const WIND_PAGE_NONE: u32 = u32::MAX;

/// This frame's wind page pool, written by the compute pass.
pub const WIND_FIELD_HANDLE: Handle<ShaderBuffer> =
    uuid_handle!("bc137689-d286-45e8-af64-51559b859ac9");

/// Last frame's wind page pool, sampled by the motion-vector prepass.
pub const WIND_FIELD_PREVIOUS_HANDLE: Handle<ShaderBuffer> =
    uuid_handle!("4452520b-3655-4d6d-a55d-03a678da0a38");

/// The shared [`WindGlobalsData`](crate::wind::core::WindGlobalsData) buffer every wind-affected material binds.
pub const WIND_GLOBALS_HANDLE: Handle<ShaderBuffer> =
    uuid_handle!("c4f67e34-8540-4d11-8769-0c4167975ed1");

/// The world-aligned 3D wind-velocity field, streamed in chunks.
///
/// The world is divided into cubic chunks of [`WIND_VOLUME_RESOLUTION`]³
/// texels. Chunks around the [`WindFocus`](crate::wind::components::WindFocus) are resident: each holds one page of
/// a fixed pool, a storage buffer of `xz` wind velocity (m/s) texels. A
/// compute pass fills every resident page each frame from
/// [`GlobalAmbientWind`]; wind-affected materials sample it by world position
/// with a trilinear filter that looks each tap up in [`WindChunks`]. Outside the
/// resident chunks the field reads a steady ambient wind.
///
/// Magnitude is derived when sampling rather than stored, because the filtered
/// magnitude of a neighbourhood is not the magnitude of its filtered velocity.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct WindVolume {
    /// World-space size of a single texel, in meters.
    pub texel_size: f32,
}

impl WindVolume {
    /// World-space edge length of one chunk.
    pub fn chunk_size(&self) -> f32 {
        self.texel_size * WIND_VOLUME_RESOLUTION as f32
    }

    /// The chunk containing `world_pos`.
    pub fn chunk_of(&self, world_pos: Vec3) -> IVec3 {
        (world_pos / self.chunk_size()).floor().as_ivec3()
    }

    /// World-space bounds of `chunk`, grown by `margin` on every side.
    pub fn chunk_aabb(&self, chunk: IVec3, margin: f32) -> Aabb {
        let size = self.chunk_size();
        Aabb {
            center: ((chunk.as_vec3() + 0.5) * size).into(),
            half_extents: Vec3A::splat(size / 2.0 + margin),
        }
    }
}

/// How much of the wind field is resident around the [`WindFocus`](crate::wind::components::WindFocus). A resident
/// chunk holds a page in the pool and is filled by the compute pass every
/// frame; outside resident chunks, materials read a steady ambient wind.
///
/// NOTE: read once at startup to size the page pool; insert it before the
/// plugins run [`WindSetup`](crate::wind::plugin::WindSetup) to change it.
#[derive(Resource, Clone, Copy, Debug, Reflect)]
#[reflect(Resource)]
pub struct WindFocusSettings {
    /// How many chunks around the focus are resident, along x and z.
    pub radius: u32,
    /// How many chunk layers above and below the focus are resident.
    pub vertical_radius: u32,
    /// How far beyond `radius` a resident chunk may fall before it is freed,
    /// so a focus moving back and forth across a chunk border doesn't
    /// reallocate pages every frame.
    pub hysteresis: u32,
}

impl Default for WindFocusSettings {
    fn default() -> Self {
        Self {
            radius: 1,
            vertical_radius: 1,
            hysteresis: 1,
        }
    }
}

impl WindFocusSettings {
    /// Half extent, in chunks, of the region the page table covers.
    pub fn region_half_extent(&self) -> UVec3 {
        let horizontal = self.radius + self.hysteresis;
        UVec3::new(horizontal, self.vertical_radius, horizontal)
    }

    /// Extent, in chunks, of the region the page table covers.
    pub fn region_size(&self) -> UVec3 {
        self.region_half_extent() * 2 + UVec3::ONE
    }

    /// Pages needed so every chunk in the region can be resident at once.
    pub fn page_capacity(&self) -> u32 {
        self.region_size().element_product()
    }
}

/// Which chunks of the [`WindVolume`] are resident, and in which page.
///
/// Maintained by [`update_wind_chunks`](crate::wind::systems::update_wind_chunks)
/// around the [`WindFocus`](crate::wind::components::WindFocus). A chunk gets a page once it is within
/// [`WindFocusSettings::radius`] and wanted (e.g. in view), and keeps it until
/// it leaves the region or is no longer kept; freeing only returns the page to
/// the pool, and the compute pass overwrites it on its next use.
///
/// Built by the plugin from [`WindFocusSettings`] at startup; read-only outside
/// the crate.
#[derive(Resource, Clone, Debug, ExtractResource)]
#[extract_app(RenderApp)]
pub struct WindChunks {
    /// Chunk coordinate of the region's minimum corner.
    pub(crate) region_origin: IVec3,
    /// Extent of the region, in chunks.
    pub(crate) region_size: UVec3,
    /// The page table: for each chunk in the region, the index of the pool page
    /// holding its texels, or [`WIND_PAGE_NONE`] if it has none. A flattened 3D
    /// grid of `region_size` chunks; see [`Self::table_index`].
    pub(crate) table: Vec<u32>,
    /// The chunk each pool page holds, `None` if the page is free.
    pub(crate) pages: Vec<Option<IVec3>>,
    /// Pages that took a new chunk in the last update that changed anything.
    /// Their previous-frame copy still holds whatever the page held before.
    pub(crate) fresh: Vec<u32>,
    half_extent: IVec3,
    reach: IVec3,
}

impl WindChunks {
    pub(crate) fn new(settings: &WindFocusSettings) -> Self {
        let capacity = settings.page_capacity() as usize;
        Self {
            // Never a valid origin, so the first update always reports a change.
            region_origin: IVec3::MIN,
            region_size: settings.region_size(),
            table: vec![WIND_PAGE_NONE; capacity],
            pages: vec![None; capacity],
            fresh: Vec::new(),
            half_extent: settings.region_half_extent().as_ivec3(),
            reach: IVec3::new(
                settings.radius as i32,
                settings.vertical_radius as i32,
                settings.radius as i32,
            ),
        }
    }

    /// Index of `chunk` in [`Self::table`], if it is in the region.
    pub(crate) fn table_index(&self, chunk: IVec3) -> Option<usize> {
        let size = self.region_size.as_ivec3();
        let cell = chunk - self.region_origin;
        (cell.cmpge(IVec3::ZERO).all() && cell.cmplt(size).all())
            .then(|| (cell.x + cell.y * size.x + cell.z * size.x * size.y) as usize)
    }

    /// The page holding `chunk`, if it is resident.
    pub fn page_of(&self, chunk: IVec3) -> Option<u32> {
        self.table_index(chunk)
            .map(|index| self.table[index])
            .filter(|&page| page != WIND_PAGE_NONE)
    }

    /// The chunks that are currently resident, in page order.
    pub fn resident_chunks(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.pages.iter().flatten().copied()
    }

    /// Number of resident chunks.
    pub fn resident_count(&self) -> usize {
        self.resident_chunks().count()
    }

    /// Recentres the region on the chunk `focus`. Chunks within reach that
    /// `want` accepts get a page; resident chunks keep theirs while they are in
    /// the region and `keep` accepts them. `keep` should be looser than `want`
    /// (as the region is wider than the reach), so a chunk on the boundary
    /// doesn't reallocate every frame. Returns whether anything changed.
    ///
    /// Passing `|_| true` for both keeps everything in reach. Freeing is
    /// lossless for the current field: pages are regenerated from noise and
    /// time every frame, so a chunk that returns gets exactly the wind it would
    /// have had, and it is filled before any camera samples it.
    pub fn update(
        &mut self,
        focus: IVec3,
        want: impl Fn(IVec3) -> bool,
        keep: impl Fn(IVec3) -> bool,
    ) -> bool {
        self.fresh.clear();

        let origin = focus - self.half_extent;
        let mut changed = origin != self.region_origin;
        self.region_origin = origin;

        for page in &mut self.pages {
            if let Some(chunk) = *page
                && (!(chunk - focus).abs().cmple(self.half_extent).all() || !keep(chunk))
            {
                *page = None;
                changed = true;
            }
        }
        if changed {
            self.rebuild_table();
        }

        let reach = self.reach;
        for z in -reach.z..=reach.z {
            for y in -reach.y..=reach.y {
                for x in -reach.x..=reach.x {
                    let chunk = focus + IVec3::new(x, y, z);
                    if self.page_of(chunk).is_some() || !want(chunk) {
                        continue;
                    }
                    // Lowest free page first, which keeps resident pages packed
                    // near the start of the pool.
                    let Some(page) = self.pages.iter().position(Option::is_none) else {
                        continue;
                    };
                    let Some(index) = self.table_index(chunk) else {
                        continue;
                    };
                    self.pages[page] = Some(chunk);
                    self.table[index] = page as u32;
                    self.fresh.push(page as u32);
                    changed = true;
                }
            }
        }

        changed
    }

    fn rebuild_table(&mut self) {
        self.table.fill(WIND_PAGE_NONE);
        for page in 0..self.pages.len() {
            if let Some(chunk) = self.pages[page]
                && let Some(index) = self.table_index(chunk)
            {
                self.table[index] = page as u32;
            }
        }
    }
}

/// An ambient wind that affects the entire scene, analogous to
/// [`GlobalAmbientLight`](bevy_light::GlobalAmbientLight). Baked into the
/// [`WindVolume`] by the compute pass.
#[derive(Resource, Debug, Clone, Copy, Reflect, PartialEq, ExtractResource)]
#[extract_app(RenderApp)]
#[reflect(Resource)]
pub struct GlobalAmbientWind {
    /// Horizontal direction the wind blows toward: `x` is world x, `y` is world z.
    pub direction: Vec2,
    /// Wind speed, in m/s.
    pub strength: f32,
    /// World-space size of the gust pattern.
    pub noise_scale: f32,
    /// How fast gusts travel along the wind direction.
    pub scroll_speed: f32,
    /// High-frequency flutter baked into the field, in m/s.
    pub micro_strength: f32,
}

impl GlobalAmbientWind {
    pub const NONE: Self = Self {
        strength: 0.,
        micro_strength: 0.,
        ..Self::NORMAL
    };

    pub const MILD: Self = Self {
        strength: 0.2,
        scroll_speed: 0.025,
        micro_strength: 0.05,
        ..Self::NORMAL
    };

    pub const NORMAL: Self = Self {
        direction: Vec2::new(1.0, 0.5),
        strength: 0.4,
        noise_scale: 0.01,
        scroll_speed: 0.05,
        micro_strength: 0.1,
    };

    pub const STRONG: Self = Self {
        strength: 0.6,
        scroll_speed: 0.1,
        micro_strength: 0.2,
        ..Self::NORMAL
    };

    pub const STORM: Self = Self {
        strength: 0.8,
        scroll_speed: 0.15,
        micro_strength: 0.3,
        ..Self::NORMAL
    };

    /// [`Self::direction`] normalized, so its length can't scale the wind.
    /// A zero direction falls back to +x rather than silently disabling wind;
    /// use [`Self::strength`] for that.
    pub fn unit_direction(&self) -> Vec2 {
        self.direction.normalize_or(Vec2::X)
    }
}

impl Default for GlobalAmbientWind {
    fn default() -> Self {
        Self::NORMAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> WindFocusSettings {
        WindFocusSettings {
            radius: 1,
            vertical_radius: 0,
            hysteresis: 1,
        }
    }

    fn table_entry(chunks: &WindChunks, chunk: IVec3) -> u32 {
        chunks.table[chunks.table_index(chunk).expect("chunk is in the region")]
    }

    #[test]
    fn allocates_reach_around_focus() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);

        assert!(chunks.update(IVec3::ZERO, |_| true, |_| true));

        assert_eq!(chunks.resident_count(), 9);
        for x in -1..=1 {
            for z in -1..=1 {
                let chunk = IVec3::new(x, 0, z);
                let page = chunks
                    .page_of(chunk)
                    .expect("chunk within reach is resident");
                assert_eq!(chunks.pages[page as usize], Some(chunk));
                assert_eq!(table_entry(&chunks, chunk), page);
            }
        }
        assert_eq!(chunks.page_of(IVec3::new(2, 0, 0)), None);
    }

    #[test]
    fn unchanged_focus_is_a_no_op() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);
        chunks.update(IVec3::ZERO, |_| true, |_| true);

        assert!(!chunks.update(IVec3::ZERO, |_| true, |_| true));
    }

    #[test]
    fn hysteresis_keeps_chunks_until_they_leave_the_region() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);
        chunks.update(IVec3::ZERO, |_| true, |_| true);
        let page = chunks.page_of(IVec3::new(-1, 0, 0)).unwrap();

        // One chunk over: (-1, 0, 0) is now 2 away, beyond reach but inside the
        // region, so it keeps its page.
        chunks.update(IVec3::new(1, 0, 0), |_| true, |_| true);
        assert_eq!(chunks.page_of(IVec3::new(-1, 0, 0)), Some(page));
        assert_eq!(chunks.resident_count(), 12);

        // Another chunk over: 3 away, outside the region, freed.
        chunks.update(IVec3::new(2, 0, 0), |_| true, |_| true);
        assert_eq!(chunks.page_of(IVec3::new(-1, 0, 0)), None);
        assert_eq!(
            chunks.pages.iter().filter(|s| s.is_some()).count(),
            chunks.resident_count()
        );
    }

    #[test]
    fn freed_pages_are_reused() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);

        // Jump clear of the region each time, so every page is recycled.
        for x in 0..50 {
            chunks.update(IVec3::new(x * 5, 0, 0), |_| true, |_| true);
            assert_eq!(chunks.resident_count(), 9);
        }

        let mut pages: Vec<u32> = (0..9)
            .map(|i| {
                chunks
                    .page_of(IVec3::new(245 + i % 3 - 1, 0, i / 3 - 1))
                    .unwrap()
            })
            .collect();
        pages.sort_unstable();
        pages.dedup();
        assert_eq!(pages.len(), 9, "resident chunks share no page");
        assert!(pages.iter().all(|&p| p < s.page_capacity()));
    }

    #[test]
    fn culled_chunks_get_no_page() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);

        // Only chunks ahead (+z) are in view.
        chunks.update(IVec3::ZERO, |chunk| chunk.z >= 0, |chunk| chunk.z >= 0);

        assert_eq!(chunks.resident_count(), 6);
        assert_eq!(chunks.page_of(IVec3::new(0, 0, -1)), None);
        assert!(chunks.page_of(IVec3::new(0, 0, 1)).is_some());
    }

    #[test]
    fn turning_frees_and_reallocates() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);
        chunks.update(IVec3::ZERO, |chunk| chunk.z >= 0, |chunk| chunk.z >= 0);

        // Same focus, now looking the other way.
        assert!(chunks.update(IVec3::ZERO, |chunk| chunk.z <= 0, |chunk| chunk.z <= 0));

        assert_eq!(chunks.page_of(IVec3::new(0, 0, 1)), None);
        assert!(chunks.page_of(IVec3::new(0, 0, -1)).is_some());
        assert_eq!(chunks.resident_count(), 6);
        assert_eq!(chunks.pages.iter().flatten().count(), 6);
        assert_eq!(
            chunks.fresh.len(),
            3,
            "only the newly visible row was allocated"
        );
    }

    #[test]
    fn negative_coordinates_index_the_table() {
        let s = settings();
        let mut chunks = WindChunks::new(&s);
        chunks.update(IVec3::new(-5, -3, -7), |_| true, |_| true);

        let chunk = IVec3::new(-6, -3, -8);
        let page = chunks.page_of(chunk).unwrap();
        assert_eq!(table_entry(&chunks, chunk), page);
        assert_eq!(
            chunks
                .table
                .iter()
                .filter(|&&p| p != WIND_PAGE_NONE)
                .count(),
            9
        );
    }
}
