use bevy_asset::Handle;
use bevy_derive::{Deref, DerefMut};
use bevy_ecs::prelude::*;
use bevy_image::Image;
use bevy_math::Vec2;
use bevy_reflect::Reflect;
use bevy_utils::default;

#[derive(Resource, Deref, DerefMut, Clone)]
pub struct WindTexture(pub Handle<Image>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect, Default)]
pub enum WindPreset {
    None,
    #[default]
    Normal,
    Mild,
    Strong,
    Storm,
}

#[derive(Debug, Clone, Copy, Reflect, PartialEq)]
pub struct Wind {
    pub direction: Vec2,
    pub strength: f32,
    pub noise_scale: f32,
    pub scroll_speed: f32,
    pub micro_strength: f32,
}

#[derive(Resource, Debug, Reflect, PartialEq)]
#[reflect(Resource)]
pub struct GlobalWind {
    pub preset: WindPreset,
    pub current: Wind,
    pub previous: Wind,
}

impl Default for GlobalWind {
    fn default() -> Self {
        let preset = WindPreset::default();
        Self {
            preset,
            current: preset.into(),
            previous: preset.into(),
        }
    }
}

impl Default for Wind {
    fn default() -> Self {
        let direction = Vec2::new(1.0, 0.5).normalize();
        Self {
            direction,
            strength: 0.4,
            noise_scale: 0.01,
            scroll_speed: 0.05,
            micro_strength: 0.1,
        }
    }
}

impl From<WindPreset> for GlobalWind {
    fn from(value: WindPreset) -> Self {
        Self {
            preset: value,
            current: value.into(),
            previous: value.into(),
        }
    }
}

impl From<WindPreset> for Wind {
    fn from(preset: WindPreset) -> Self {
        match preset {
            WindPreset::Normal => Wind::default(),
            WindPreset::None => Wind {
                strength: 0.,
                micro_strength: 0.,
                ..default()
            },
            WindPreset::Mild => Wind {
                strength: 0.2,
                scroll_speed: 0.025,
                micro_strength: 0.05,
                ..default()
            },
            WindPreset::Strong => Wind {
                strength: 0.6,
                scroll_speed: 0.1,
                micro_strength: 0.2,
                ..default()
            },
            WindPreset::Storm => Wind {
                strength: 0.8,
                scroll_speed: 0.15,
                micro_strength: 0.3,
                ..default()
            },
        }
    }
}
