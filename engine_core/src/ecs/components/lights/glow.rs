use super::light_settings::LightSettings;
use crate::ecs::reflect_field::{FieldInfo, Reflect, ReflectField};
use ecs_component::ecs_component;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Controls sprite-shaped light emission for an entity.
#[ecs_component]
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default, rename_all = "snake_case")]
pub struct Glow {
    /// Shared color, intensity, layer, and sampling settings.
    pub settings: LightSettings,
    /// Halo spread in world units.
    pub halo_spread: f32,
}

impl Reflect for Glow {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        let mut fields = vec![f32::field_info(&mut self.halo_spread, "halo_spread")];
        fields.extend(self.settings.fields());
        fields
    }
}

impl Glow {
    /// Clamps authored numeric settings to the supported runtime ranges.
    pub fn normalize_settings(&mut self) {
        self.settings.normalize();
        self.halo_spread = normalize_float(self.halo_spread, 0.0, 256.0, 16.0);
    }

    /// Validates common emission values and the halo spread.
    pub fn validate(&self) -> Result<(), GlowValidationError> {
        self.settings
            .validate()
            .map_err(GlowValidationError::LightSettings)?;
        if !self.halo_spread.is_finite() || !(0.0..=256.0).contains(&self.halo_spread) {
            return Err(GlowValidationError::InvalidHaloSpread);
        }
        Ok(())
    }
}

fn normalize_float(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

impl Default for Glow {
    fn default() -> Self {
        Self {
            settings: LightSettings::default(),
            halo_spread: 16.0,
        }
    }
}

/// Invalid glow authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlowValidationError {
    /// Shared color, intensity, or sampling settings are invalid.
    LightSettings(super::light_settings::LightSettingsValidationError),
    /// Halo spread must be finite and between zero and 256.
    InvalidHaloSpread,
}

impl Display for GlowValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LightSettings(error) => Display::fmt(error, formatter),
            Self::InvalidHaloSpread => {
                formatter.write_str("glow halo spread must be finite and between zero and 256")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Glow, GlowValidationError};
    use crate::ecs::components::{
        LightSettings, LightSettingsValidationError, LightStyle, LightingLayerScope,
    };
    use crate::ecs::reflect_field::Reflect;
    use bishop::prelude::vec3;

    #[test]
    fn light_source_glow_default_uses_neutral_emission_settings() {
        let glow = Glow::default();

        assert_eq!(glow.settings.color, vec3(1.0, 1.0, 1.0));
        assert_eq!(glow.settings.intensity, 1.0);
        assert_eq!(glow.halo_spread, 16.0);
        assert_eq!(glow.settings.layer_scope, LightingLayerScope::OwningLayer);
        assert_eq!(glow.settings.style, LightStyle::Smooth);
        assert_eq!(glow.settings.pixel_size, 1);
    }

    #[test]
    fn light_source_glow_round_trips_authored_settings() -> Result<(), ron::Error> {
        let glow = Glow {
            settings: LightSettings {
                color: vec3(0.2, 0.5, 0.9),
                intensity: 3.5,
                layer_scope: LightingLayerScope::AllVisibleLayers,
                style: LightStyle::Pixel,
                pixel_size: 4,
            },
            halo_spread: 40.0,
        };

        let serialized = ron::to_string(&glow)?;
        let restored: Glow = ron::from_str(&serialized)?;

        assert_eq!(restored.settings.color, glow.settings.color);
        assert_eq!(restored.settings.intensity, glow.settings.intensity);
        assert_eq!(restored.halo_spread, glow.halo_spread);
        assert_eq!(restored.settings.layer_scope, glow.settings.layer_scope);
        assert_eq!(restored.settings.style, glow.settings.style);
        assert_eq!(restored.settings.pixel_size, glow.settings.pixel_size);
        Ok(())
    }

    #[test]
    fn light_source_glow_normalizes_numeric_settings_at_runtime_boundary() {
        let mut glow = Glow {
            settings: LightSettings {
                color: vec3(-0.5, 1.5, f32::NAN),
                intensity: 30.0,
                pixel_size: 20,
                ..Default::default()
            },
            halo_spread: f32::NAN,
        };

        glow.normalize_settings();

        assert_eq!(glow.settings.color, vec3(0.0, 1.0, 1.0));
        assert_eq!(glow.settings.intensity, 20.0);
        assert_eq!(glow.halo_spread, 16.0);
        assert_eq!(glow.settings.pixel_size, 16);
    }

    #[test]
    fn light_source_glow_reflects_common_settings_and_its_source_specific_field() {
        let mut glow = Glow::default();
        let fields = glow.fields();
        for name in ["halo_spread", "color", "intensity", "pixel_size"] {
            assert!(fields.iter().any(|field| field.name == name), "missing {name}");
        }
    }

    #[test]
    fn light_source_glow_validation_rejects_invalid_common_settings() {
        let mut glow = Glow::default();
        glow.settings.intensity = f32::INFINITY;
        assert_eq!(
            glow.validate(),
            Err(GlowValidationError::LightSettings(
                LightSettingsValidationError::InvalidIntensity
            ))
        );
    }
}
