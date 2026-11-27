use bevy_derive::{Deref, DerefMut};
use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;

/// Marker component to enable wind effects for an entity.
///
/// Enables `#ifdef WIND_AFFECTED` in shaders, applying all wind-related vertex displacements.
#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Clone)]
pub struct WindAffected;

/// The entity the wind field is streamed around: chunks near it are resident,
/// everything farther away reads the plain ambient wind.
///
/// Without one, the first 3D camera is used. With several, the first is used.
#[derive(Component, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Component, Clone)]
pub struct WindFocus;

/// Put on a camera to skip simulating wind chunks outside its view frustum.
///
/// Out-of-view geometry that casts shadows into view reads the steady ambient
/// wind; widen [`margin`](Self::margin) if that shows.
#[derive(Component, Reflect, Clone, Copy, Debug)]
#[reflect(Component, Clone)]
pub struct WindCulling {
    /// Extra distance around the view frustum, in meters, within which chunks
    /// still count as visible.
    pub margin: f32,
}

impl Default for WindCulling {
    fn default() -> Self {
        Self { margin: 2.0 }
    }
}

/// Component to multiply the `strength` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.strength` in shaders, controlling the main macro wind displacement strength.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct Strength(pub f32);

/// Component to multiply the `s_curve_strength` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.s_curve_strength` in shaders, controlling the 'S' shape wiggle size.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct SCurveStrength(pub f32);

/// Component to multiply the `s_curve_speed` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.s_curve_speed` in shaders, controlling the 'S' shape wiggle animation speed.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct SCurveSpeed(pub f32);

/// Component to multiply the `s_curve_frequency` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.s_curve_frequency` in shaders, controlling the spatial frequency (tiling)
/// of the 'S' shape wiggles along the Y-axis.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct SCurveFrequency(pub f32);

/// Component to multiply the `bop_strength` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.bop_strength` in shaders, controlling the size of the vertical 'bop' animation.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct BopStrength(pub f32);

/// Component to multiply the `bop_speed` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.bop_speed` in shaders, controlling the speed of the vertical 'bop' animation.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct BopSpeed(pub f32);

/// Component to multiply the `twist_strength` field of an entity's [`WindOptions`](crate::prelude::WindOptions).
///
/// Corresponds to `wind.twist_strength` in shaders, controlling the twist applied by the macro wind.
///
/// This effect is disabled if `BILLBOARDING` is active.
#[derive(Component, Clone, Debug, Reflect, Deref, DerefMut)]
#[reflect(Component)]
pub struct TwistStrength(pub f32);

/// Marker component to disable secondary wind effects for performance.
///
/// Enables `#ifdef WIND_LOW_QUALITY` in shaders, which disables S-curve,
/// and bop calculations.
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component)]
pub struct LowQuality;
