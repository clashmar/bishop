use super::light_settings::{
    LightSettings, LightSettingsValidationError,
};
use super::shadow_settings::{ShadowSettings, ShadowSettingsValidationError};
use crate::ecs::reflect_field::{FieldInfo, Reflect, ReflectField};
use bishop::prelude::{vec2, Vec2};
use ecs_component::ecs_component;
use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use std::fmt::{Display, Formatter};

/// A directionally uniform room light source.
#[ecs_component]
#[serde_as]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectionalLight {
    /// Authored direction; normalized for runtime use.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub direction: Vec2,
    /// Shared color, intensity, layer, and sampling settings.
    pub settings: LightSettings,
    /// Shadow filtering settings. Zero softness retains hard shadows.
    pub shadow: ShadowSettings,
}

impl DirectionalLight {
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

    /// Validates all authored parameters without changing them.
    pub fn validate(&self) -> Result<(), DirectionalLightValidationError> {
        if self.normalized_direction().is_none() {
            return Err(DirectionalLightValidationError::InvalidDirection);
        }
        self.settings
            .validate()
            .map_err(DirectionalLightValidationError::LightSettings)?;
        self.shadow
            .validate()
            .map_err(DirectionalLightValidationError::ShadowSettings)?;
        Ok(())
    }
}

impl Reflect for DirectionalLight {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        let mut fields = vec![Vec2::field_info(&mut self.direction, "direction")];
        fields.extend(self.settings.fields());
        fields.extend(self.shadow.fields());
        fields
    }
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: vec2(1.0, 0.0),
            settings: LightSettings::default(),
            shadow: ShadowSettings::default(),
        }
    }
}

/// Invalid directional-light authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectionalLightValidationError {
    /// Direction must be finite and non-zero.
    InvalidDirection,
    /// Shared light settings are invalid.
    LightSettings(LightSettingsValidationError),
    /// Shadow settings are invalid.
    ShadowSettings(ShadowSettingsValidationError),
}

impl Display for DirectionalLightValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDirection => {
                formatter.write_str("directional-light direction must be finite and non-zero")
            }
            Self::LightSettings(error) => Display::fmt(error, formatter),
            Self::ShadowSettings(error) => Display::fmt(error, formatter),
        }
    }
}
