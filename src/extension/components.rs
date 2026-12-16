use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;

/// Disables displacement on shadows.
///
/// Enables `#ifdef STATIC_SHADOWS` in shaders.
///
/// Only supported with [`ExtendedWindAffectedMaterial`](crate::prelude::ExtendedWindAffectedMaterial).
///
/// [`InstancedWindAffectedMaterial`](crate::prelude::InstancedWindAffectedMaterial) has no support for shadows currently,
/// because it is not using the standard PBR lighting.
///
/// TODO: <https://github.com/NicoZweifel/bevy_feronia/issues/49>
#[derive(Component, Debug, Reflect, Default, Clone)]
#[reflect(Component, Debug, Clone)]
pub struct StaticShadow;

/// Marker to make base [`StandardMaterial`](bevy_pbr::StandardMaterial) unlit.
///
/// Only supported with [`ExtendedWindAffectedMaterial`](crate::prelude::ExtendedWindAffectedMaterial).
#[derive(Component, Clone, Debug, Reflect, Default)]
#[reflect(Component, Clone, Debug)]
pub struct Unlit;
