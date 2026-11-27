use bevy_asset::Handle;
use bevy_derive::{Deref, DerefMut};
use bevy_ecs::prelude::*;
use bevy_image::Image;
use bevy_math::Vec2;
use bevy_reflect::Reflect;

#[derive(Resource, Deref, DerefMut, Clone)]
pub struct WindTexture(pub Handle<Image>);

/// An ambient wind that affects the entire scene, analogous to
/// [`GlobalAmbientLight`](bevy_light::GlobalAmbientLight).
#[derive(Resource, Debug, Clone, Copy, Reflect, PartialEq)]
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
}

impl Default for GlobalAmbientWind {
    fn default() -> Self {
        Self::NORMAL
    }
}
