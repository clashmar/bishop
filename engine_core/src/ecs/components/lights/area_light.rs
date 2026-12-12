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

/// A rectangular area light with deterministic fixed sampling.
#[ecs_component]
#[serde_as]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaLight {
    /// Position offset from the owning entity.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub offset: Vec2,
    /// Rectangle width in world units.
    pub width: f32,
    /// Rectangle height in world units.
    pub height: f32,
    /// Rectangle rotation in degrees.
    pub rotation_degrees: f32,
    /// Maximum light range in world units.
    pub range: f32,
    /// Falloff exponent.
    pub attenuation: f32,
    /// Shared color, intensity, layer, and sampling settings.
    pub settings: LightSettings,
    /// Shadow filtering settings. Zero softness retains hard shadows.
    pub shadow: ShadowSettings,
}

impl AreaLight {
    /// Validates all authored parameters without changing them.
    pub fn validate(&self) -> Result<(), AreaLightValidationError> {
        if !self.offset.x.is_finite() || !self.offset.y.is_finite() {
            return Err(AreaLightValidationError::NonFiniteOffset);
        }
        if !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
        {
            return Err(AreaLightValidationError::InvalidDimensions);
        }
        if !self.rotation_degrees.is_finite() {
            return Err(AreaLightValidationError::NonFiniteRotation);
        }
        if !self.range.is_finite() || self.range <= 0.0 {
            return Err(AreaLightValidationError::InvalidRange);
        }
        if !self.attenuation.is_finite() || self.attenuation < 0.0 {
            return Err(AreaLightValidationError::InvalidAttenuation);
        }
        self.settings
            .validate()
            .map_err(AreaLightValidationError::LightSettings)?;
        self.shadow
            .validate()
            .map_err(AreaLightValidationError::ShadowSettings)?;
        Ok(())
    }
}

impl Reflect for AreaLight {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        let mut fields = vec![
            Vec2::field_info(&mut self.offset, "offset"),
            f32::field_info(&mut self.width, "width"),
            f32::field_info(&mut self.height, "height"),
            f32::field_info(&mut self.rotation_degrees, "rotation_degrees"),
            f32::field_info(&mut self.range, "range"),
            f32::field_info(&mut self.attenuation, "attenuation"),
        ];
        fields.extend(self.settings.fields());
        fields.extend(self.shadow.fields());
        fields
    }
}

impl Default for AreaLight {
    fn default() -> Self {
        Self {
            offset: vec2(0.0, 0.0),
            width: 16.0,
            height: 16.0,
            rotation_degrees: 0.0,
            range: 64.0,
            attenuation: 1.0,
            settings: LightSettings::default(),
            shadow: ShadowSettings::default(),
        }
    }
}

/// Invalid area-light authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaLightValidationError {
    /// Position offset must be finite.
    NonFiniteOffset,
    /// Width and height must both be finite and positive.
    InvalidDimensions,
    /// Rotation must be finite.
    NonFiniteRotation,
    /// Range must be finite and positive.
    InvalidRange,
    /// Attenuation must be finite and non-negative.
    InvalidAttenuation,
    /// Shared light settings are invalid.
    LightSettings(LightSettingsValidationError),
    /// Shadow settings are invalid.
    ShadowSettings(ShadowSettingsValidationError),
}

impl Display for AreaLightValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteOffset => formatter.write_str("area-light offset must be finite"),
            Self::InvalidDimensions => {
                formatter.write_str("area-light width and height must be finite and positive")
            }
            Self::NonFiniteRotation => {
                formatter.write_str("area-light rotation must be finite")
            }
            Self::InvalidRange => formatter.write_str("area-light range must be finite and positive"),
            Self::InvalidAttenuation => {
                formatter.write_str("area-light attenuation must be finite and non-negative")
            }
            Self::LightSettings(error) => Display::fmt(error, formatter),
            Self::ShadowSettings(error) => Display::fmt(error, formatter),
        }
    }
}
