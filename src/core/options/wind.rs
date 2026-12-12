use crate::prelude::*;
use bevy_reflect::Reflect;
use std::f32::consts::PI;

/// How one material reacts to wind: whether it is affected at all, and how its
/// secondary motion (S-curve, bop, twist) is tuned.
///
/// Resolved from the wind components on the prefab's layer, scene root and
/// parts: [`WindAffected`] and [`LowQuality`] turn the flags on, and each
/// tuning component ([`Strength`], [`SCurveSpeed`], ...) multiplies the
/// matching default below. The wind itself (direction, speed) comes from the
/// [`WindVolume`]; the shader scales the response by the speed it samples.
#[derive(Clone, Debug, Reflect, Copy, PartialEq)]
pub struct WindOptions {
    pub affected: bool,
    pub low_quality: bool,
    /// Multiplier over the wind speed sampled from the volume.
    pub strength: f32,
    pub s_curve_speed: f32,
    pub s_curve_strength: f32,
    pub s_curve_frequency: f32,
    pub bop_speed: f32,
    pub bop_strength: f32,
    pub twist_strength: f32,
}

impl Default for WindOptions {
    fn default() -> Self {
        Self {
            affected: false,
            low_quality: false,
            strength: 1.0,
            s_curve_speed: 6.,
            s_curve_strength: 0.01,
            s_curve_frequency: PI,
            bop_speed: 3.5,
            bop_strength: 0.01,
            twist_strength: 0.02,
        }
    }
}

impl WindOptions {
    pub fn from_data(data: &MaterialOptionDataItem) -> Self {
        Self::default().with_data(data)
    }

    pub fn with_data(mut self, data: &MaterialOptionDataItem) -> Self {
        self.affected |= data.wind_affected.is_some();
        self.low_quality |= data.low_q.is_some();

        if let Some(val) = data.wind_strength {
            self.strength *= **val;
        }
        if let Some(val) = data.s_curve_speed {
            self.s_curve_speed *= **val;
        }
        if let Some(val) = data.s_curve_strength {
            self.s_curve_strength *= **val;
        }
        if let Some(val) = data.s_curve_frequency {
            self.s_curve_frequency *= **val;
        }
        if let Some(val) = data.bop_speed {
            self.bop_speed *= **val;
        }
        if let Some(val) = data.bop_strength {
            self.bop_strength *= **val;
        }
        if let Some(val) = data.twist_strength {
            self.twist_strength *= **val;
        }

        self
    }

    pub fn with(mut self, other: Self) -> Self {
        self.affected |= other.affected;
        self.low_quality |= other.low_quality;
        self.strength = other.strength;
        self.s_curve_speed = other.s_curve_speed;
        self.s_curve_strength = other.s_curve_strength;
        self.s_curve_frequency = other.s_curve_frequency;
        self.bop_speed = other.bop_speed;
        self.bop_strength = other.bop_strength;
        self.twist_strength = other.twist_strength;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_data() -> MaterialOptionDataItem<'static, 'static> {
        unsafe { std::mem::zeroed() }
    }

    #[test]
    fn test_wind_with_data() {
        // Arrange
        let options = WindOptions::default();
        let affected = WindAffected;
        let low_q = LowQuality;
        let strength = Strength(2.0);
        let data = MaterialOptionDataItem {
            wind_affected: Some(&affected),
            low_q: Some(&low_q),
            wind_strength: Some(&strength),
            ..empty_data()
        };

        // Act
        let result = options.with_data(&data);

        // Assert
        assert!(result.affected);
        assert!(result.low_quality);
        assert_eq!(result.strength, 2.0);
    }

    #[test]
    fn test_wind_with() {
        // Arrange
        let base = WindOptions {
            affected: false,
            low_quality: false,
            ..Default::default()
        };
        let other = WindOptions {
            affected: true,
            low_quality: true,
            ..Default::default()
        };

        // Act
        let result = base.with(other);

        // Assert
        assert!(result.affected);
        assert!(result.low_quality);
    }
}
