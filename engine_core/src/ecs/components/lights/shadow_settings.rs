use crate::ecs::reflect_field::{FieldInfo, Reflect, ReflectField};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Shadow filtering settings shared by direct light sources.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShadowSettings {
    /// Artistic visibility-filter radius in world units. Zero retains hard shadows.
    pub softness: f32,
}

impl ShadowSettings {
    /// Validates softness without imposing an arbitrary upper bound.
    pub fn validate(&self) -> Result<(), ShadowSettingsValidationError> {
        if !self.softness.is_finite() || self.softness < 0.0 {
            return Err(ShadowSettingsValidationError::InvalidSoftness);
        }
        Ok(())
    }
}

impl Reflect for ShadowSettings {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        vec![f32::field_info(&mut self.softness, "softness")]
    }
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self { softness: 0.0 }
    }
}

/// Invalid shadow authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowSettingsValidationError {
    /// Softness must be finite and non-negative.
    InvalidSoftness,
}

impl Display for ShadowSettingsValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("shadow softness must be finite and non-negative")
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
        assert!(settings.validate().is_ok());

        settings.softness = 10_000.0;
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn light_source_shadow_settings_reject_non_finite_and_negative_softness() {
        let mut settings = ShadowSettings { softness: f32::NAN };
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
    fn light_source_shadow_settings_serialize_and_reflect_softness() -> Result<(), ron::Error> {
        let settings = ShadowSettings { softness: 2.5 };
        let mut restored: ShadowSettings = ron::from_str(&ron::to_string(&settings)?)?;
        assert_eq!(restored.softness, settings.softness);
        assert_eq!(restored.fields()[0].name, "softness");
        Ok(())
    }
}
