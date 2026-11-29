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

/// An entity-relative cone-shaped light source.
#[ecs_component]
#[serde_as]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotLight {
    /// Position offset from the owning entity.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub offset: Vec2,
    /// Authored direction; normalized for runtime use.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub direction: Vec2,
    /// Maximum light range in world units.
    pub range: f32,
    /// Falloff exponent.
    pub attenuation: f32,
    /// Inner cone angle in degrees.
    pub inner_angle_degrees: f32,
    /// Outer cone angle in degrees.
    pub outer_angle_degrees: f32,
    /// Shared color, intensity, layer, and sampling settings.
    pub settings: LightSettings,
    /// Shadow filtering settings. Zero softness retains hard shadows.
    pub shadow: ShadowSettings,
}

impl SpotLight {
    /// Returns a finite, normalized direction or `None` for invalid vectors.
    pub fn normalized_direction(&self) -> Option<Vec2> {
        normalized(self.direction)
    }

    /// Validates all authored parameters without changing them.
    pub fn validate(&self) -> Result<(), SpotLightValidationError> {
        if !self.offset.x.is_finite() || !self.offset.y.is_finite() {
            return Err(SpotLightValidationError::NonFiniteOffset);
        }
        if self.normalized_direction().is_none() {
            return Err(SpotLightValidationError::InvalidDirection);
        }
        if !self.range.is_finite() || self.range <= 0.0 {
            return Err(SpotLightValidationError::InvalidRange);
        }
        if !self.attenuation.is_finite() || self.attenuation < 0.0 {
            return Err(SpotLightValidationError::InvalidAttenuation);
        }
        if !self.inner_angle_degrees.is_finite()
            || !self.outer_angle_degrees.is_finite()
            || self.inner_angle_degrees < 0.0
            || self.outer_angle_degrees <= 0.0
            || self.inner_angle_degrees > self.outer_angle_degrees
            || self.outer_angle_degrees > 180.0
        {
            return Err(SpotLightValidationError::InvalidConeAngles);
        }
        self.settings
            .validate()
            .map_err(SpotLightValidationError::LightSettings)?;
        self.shadow
            .validate()
            .map_err(SpotLightValidationError::ShadowSettings)?;
        Ok(())
    }
}

impl Reflect for SpotLight {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        let mut fields = vec![
            Vec2::field_info(&mut self.offset, "offset"),
            Vec2::field_info(&mut self.direction, "direction"),
            f32::field_info(&mut self.range, "range"),
            f32::field_info(&mut self.attenuation, "attenuation"),
            f32::field_info(&mut self.inner_angle_degrees, "inner_angle_degrees"),
            f32::field_info(&mut self.outer_angle_degrees, "outer_angle_degrees"),
        ];
        fields.extend(self.settings.fields());
        fields.extend(self.shadow.fields());
        fields
    }
}

impl Default for SpotLight {
    fn default() -> Self {
        Self {
            offset: vec2(0.0, 0.0),
            direction: vec2(1.0, 0.0),
            range: 64.0,
            attenuation: 1.0,
            inner_angle_degrees: 20.0,
            outer_angle_degrees: 40.0,
            settings: LightSettings::default(),
            shadow: ShadowSettings::default(),
        }
    }
}

/// Invalid spotlight authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpotLightValidationError {
    /// Offset must be finite.
    NonFiniteOffset,
    /// Direction must be finite and non-zero.
    InvalidDirection,
    /// Range must be finite and positive.
    InvalidRange,
    /// Attenuation must be finite and non-negative.
    InvalidAttenuation,
    /// Cone angles must satisfy zero <= inner <= outer <= 180 degrees.
    InvalidConeAngles,
    /// Shared light settings are invalid.
    LightSettings(LightSettingsValidationError),
    /// Shadow settings are invalid.
    ShadowSettings(ShadowSettingsValidationError),
}

impl Display for SpotLightValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteOffset => formatter.write_str("spotlight offset must be finite"),
            Self::InvalidDirection => {
                formatter.write_str("spotlight direction must be finite and non-zero")
            }
            Self::InvalidRange => formatter.write_str("spotlight range must be finite and positive"),
            Self::InvalidAttenuation => {
                formatter.write_str("spotlight attenuation must be finite and non-negative")
            }
            Self::InvalidConeAngles => formatter.write_str(
                "spotlight angles must satisfy zero <= inner <= outer <= 180 degrees",
            ),
            Self::LightSettings(error) => Display::fmt(error, formatter),
            Self::ShadowSettings(error) => Display::fmt(error, formatter),
        }
    }
}

fn normalized(direction: Vec2) -> Option<Vec2> {
    let length_squared = direction.length_squared();
    if !direction.x.is_finite()
        || !direction.y.is_finite()
        || !length_squared.is_finite()
        || length_squared <= 0.0
    {
        None
    } else {
        Some(direction / length_squared.sqrt())
    }
}
