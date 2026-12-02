use crate::ecs::components::{
    LightSettings, LightSettingsValidationError, LightingLayerScope, ShadowSettings,
    ShadowSettingsValidationError,
};
use bishop::prelude::{vec2, Vec2};
use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use std::fmt::{Display, Formatter};

/// Optional room-wide directional illumination settings.
#[serde_as]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomDirectionalLight {
    /// Whether the room directional source contributes light.
    pub enabled: bool,
    /// Authored light-travel direction; normalized for rendering.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub direction: Vec2,
    /// Shared color, intensity, and sampling settings.
    pub settings: LightSettings,
    /// Shadow filtering settings.
    pub shadow: ShadowSettings,
}

impl RoomDirectionalLight {
    /// Returns a finite, normalized direction or `None` for invalid vectors.
    pub fn normalized_direction(&self) -> Option<Vec2> {
        let length_squared = self.direction.length_squared();
        if !self.direction.x.is_finite()
            || !self.direction.y.is_finite()
            || !length_squared.is_finite()
            || length_squared <= 0.0
        {
            None
        } else {
            Some(self.direction / length_squared.sqrt())
        }
    }

    /// Validates the enabled source without changing authored values.
    pub fn validate(&self) -> Result<(), RoomDirectionalLightValidationError> {
        if self.enabled && self.normalized_direction().is_none() {
            return Err(RoomDirectionalLightValidationError::InvalidDirection);
        }
        self.settings
            .validate()
            .map_err(RoomDirectionalLightValidationError::LightSettings)?;
        self.shadow
            .validate()
            .map_err(RoomDirectionalLightValidationError::ShadowSettings)?;
        Ok(())
    }

    /// Returns room lighting settings with scope fixed to every visible layer.
    pub fn all_visible_settings(self) -> LightSettings {
        LightSettings {
            layer_scope: LightingLayerScope::AllVisibleLayers,
            ..self.settings
        }
    }
}

impl Default for RoomDirectionalLight {
    fn default() -> Self {
        Self {
            enabled: false,
            direction: vec2(1.0, 0.0),
            settings: LightSettings {
                layer_scope: LightingLayerScope::AllVisibleLayers,
                ..LightSettings::default()
            },
            shadow: ShadowSettings::default(),
        }
    }
}

/// Invalid room directional-light settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomDirectionalLightValidationError {
    /// Direction must be finite and non-zero while enabled.
    InvalidDirection,
    /// Shared light settings are invalid.
    LightSettings(LightSettingsValidationError),
    /// Shadow settings are invalid.
    ShadowSettings(ShadowSettingsValidationError),
}

impl Display for RoomDirectionalLightValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDirection => {
                formatter.write_str("room directional-light direction must be finite and non-zero")
            }
            Self::LightSettings(error) => Display::fmt(error, formatter),
            Self::ShadowSettings(error) => Display::fmt(error, formatter),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RoomDirectionalLight;
    use bishop::prelude::{vec2, Vec2};
    use crate::ecs::components::{LightStyle, LightingLayerScope};

    #[test]
    fn disabled_room_directional_light_defaults_to_right_and_all_visible_layers() {
        let light = RoomDirectionalLight::default();

        assert!(!light.enabled);
        assert_eq!(light.direction, Vec2::X);
        assert_eq!(light.settings.layer_scope, LightingLayerScope::AllVisibleLayers);
        assert_eq!(light.settings.style, LightStyle::Pixel);
        assert!(light.validate().is_ok());
    }

    #[test]
    fn enabled_room_directional_light_rejects_invalid_direction() {
        let light = RoomDirectionalLight {
            enabled: true,
            direction: vec2(0.0, 0.0),
            ..RoomDirectionalLight::default()
        };

        assert!(light.validate().is_err());
    }
}
