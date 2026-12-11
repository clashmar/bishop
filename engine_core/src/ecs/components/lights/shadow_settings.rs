use crate::ecs::reflect_field::{FieldInfo, Reflect, ReflectField};
use bishop::material::{SHADOW_STRENGTH_MAX, SHADOW_STRENGTH_MIN};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Shadow filtering settings shared by direct light sources.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShadowSettings {
    /// Artistic visibility-filter radius in world units. Zero retains hard shadows.
    pub softness: f32,
    /// Fraction of the filtered shadow attenuation applied to this light.
    pub strength: f32,
    /// Fraction of available shadow reach used for linear distance attenuation. Zero disables fading.
    pub fade_strength: f32,
}

impl ShadowSettings {
    /// Minimum per-light shadow attenuation strength.
    pub const STRENGTH_MIN: f32 = SHADOW_STRENGTH_MIN;
    /// Maximum per-light shadow attenuation strength.
    pub const STRENGTH_MAX: f32 = SHADOW_STRENGTH_MAX;
    /// Minimum cast-shadow fade amount.
    pub const FADE_STRENGTH_MIN: f32 = SHADOW_STRENGTH_MIN;
    /// Maximum cast-shadow fade amount.
    pub const FADE_STRENGTH_MAX: f32 = SHADOW_STRENGTH_MAX;

    /// Validates softness without imposing an arbitrary upper bound.
    pub fn validate(&self) -> Result<(), ShadowSettingsValidationError> {
        if !self.softness.is_finite() || self.softness < 0.0 {
            return Err(ShadowSettingsValidationError::InvalidSoftness);
        }
        if !self.strength.is_finite()
            || !(Self::STRENGTH_MIN..=Self::STRENGTH_MAX).contains(&self.strength)
        {
            return Err(ShadowSettingsValidationError::InvalidStrength);
        }
        if !self.fade_strength.is_finite()
            || !(Self::FADE_STRENGTH_MIN..=Self::FADE_STRENGTH_MAX)
                .contains(&self.fade_strength)
        {
            return Err(ShadowSettingsValidationError::InvalidFadeStrength);
        }
        Ok(())
    }
}

impl Reflect for ShadowSettings {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        vec![
            f32::field_info(&mut self.softness, "softness"),
            f32::field_info(&mut self.strength, "strength"),
            f32::field_info(&mut self.fade_strength, "fade_strength"),
        ]
    }
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            softness: 0.0,
            strength: Self::STRENGTH_MAX,
            fade_strength: Self::FADE_STRENGTH_MIN,
        }
    }
}

/// Invalid shadow authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowSettingsValidationError {
    /// Softness must be finite and non-negative.
    InvalidSoftness,
    /// Strength must be finite and in the inclusive range 0..=1.
    InvalidStrength,
    /// Fade strength must be finite and in the inclusive range 0..=1.
    InvalidFadeStrength,
}

impl Display for ShadowSettingsValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSoftness => {
                formatter.write_str("shadow softness must be finite and non-negative")
            }
            Self::InvalidStrength => {
                formatter.write_str("shadow strength must be finite and in 0..=1")
            }
            Self::InvalidFadeStrength => {
                formatter.write_str("shadow fade strength must be finite and in 0..=1")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ShadowSettings, ShadowSettingsValidationError};
    use crate::ecs::reflect_field::Reflect;

    #[test]
    fn light_source_shadow_settings_default_to_hard_shadows_and_allow_unbounded_finite_softness() {
        let mut settings = ShadowSettings::default();
        assert_eq!(settings.softness, 0.0);
        assert_eq!(settings.fade_strength, ShadowSettings::FADE_STRENGTH_MIN);
        assert!(settings.validate().is_ok());

        settings.softness = 10_000.0;
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn light_source_shadow_settings_reject_non_finite_and_negative_softness() {
        let mut settings = ShadowSettings {
            softness: f32::NAN,
            ..ShadowSettings::default()
        };
        assert_eq!(
            settings.validate(),
            Err(ShadowSettingsValidationError::InvalidSoftness)
        );

        settings.softness = -0.1;
        assert_eq!(
            settings.validate(),
            Err(ShadowSettingsValidationError::InvalidSoftness)
        );
    }

    #[test]
    fn light_source_shadow_strength_defaults_to_full_and_validates_unit_interval() {
        let mut settings = ShadowSettings::default();
        assert_eq!(settings.strength, ShadowSettings::STRENGTH_MAX);
        assert!(settings.validate().is_ok());

        for strength in [ShadowSettings::STRENGTH_MIN, 0.5, ShadowSettings::STRENGTH_MAX] {
            settings.strength = strength;
            assert!(settings.validate().is_ok());
        }
        for strength in [
            f32::NAN,
            f32::INFINITY,
            ShadowSettings::STRENGTH_MIN - 0.1,
            ShadowSettings::STRENGTH_MAX + 0.1,
        ] {
            settings.strength = strength;
            let error = settings.validate().unwrap_err();
            assert_eq!(error, ShadowSettingsValidationError::InvalidStrength);
            assert_eq!(error.to_string(), "shadow strength must be finite and in 0..=1");
        }
    }

    #[test]
    fn light_source_shadow_fade_strength_defaults_to_none_and_validates_unit_interval() {
        let mut settings = ShadowSettings::default();
        assert_eq!(settings.fade_strength, ShadowSettings::FADE_STRENGTH_MIN);
        for fade_strength in [
            ShadowSettings::FADE_STRENGTH_MIN,
            0.5,
            ShadowSettings::FADE_STRENGTH_MAX,
        ] {
            settings.fade_strength = fade_strength;
            assert!(settings.validate().is_ok());
        }
        for fade_strength in [
            f32::NAN,
            f32::INFINITY,
            ShadowSettings::FADE_STRENGTH_MIN - 0.1,
            ShadowSettings::FADE_STRENGTH_MAX + 0.1,
        ] {
            settings.fade_strength = fade_strength;
            let error = settings.validate().unwrap_err();
            assert_eq!(error, ShadowSettingsValidationError::InvalidFadeStrength);
            assert_eq!(error.to_string(), "shadow fade strength must be finite and in 0..=1");
        }
    }

    #[test]
    fn light_source_shadow_settings_serialize_and_reflect_softness_strength_and_fade_strength() -> Result<(), ron::Error> {
        let settings = ShadowSettings {
            softness: 2.5,
            strength: 0.4,
            fade_strength: 0.7,
        };
        let mut restored: ShadowSettings = ron::from_str(&ron::to_string(&settings)?)?;
        assert_eq!(restored.softness, settings.softness);
        assert_eq!(restored.strength, settings.strength);
        assert_eq!(restored.fade_strength, settings.fade_strength);
        let fields = restored.fields();
        assert_eq!(fields[0].name, "softness");
        assert_eq!(fields[1].name, "strength");
        assert_eq!(fields[2].name, "fade_strength");
        Ok(())
    }

    #[test]
    fn light_source_shadow_settings_default_omitted_strength_in_ron() -> Result<(), ron::Error> {
        let settings: ShadowSettings = ron::from_str("(softness: 2.5)")?;

        assert_eq!(settings.softness, 2.5);
        assert_eq!(settings.strength, ShadowSettings::STRENGTH_MAX);
        assert_eq!(settings.fade_strength, ShadowSettings::FADE_STRENGTH_MIN);
        Ok(())
    }
}
