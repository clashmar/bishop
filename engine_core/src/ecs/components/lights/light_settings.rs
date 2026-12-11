use crate::ecs::reflect_field::{FieldInfo, Reflect, ReflectField};
use bishop::prelude::{vec3, Vec3};
use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use std::fmt::{Display, Formatter};
use strum_macros::Display as StrumDisplay;

/// Layers that a light source can illuminate.
#[derive(Clone, Copy, Debug, Default, StrumDisplay, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightingLayerScope {
    /// Only the layer that owns the light entity.
    #[default]
    #[strum(to_string = "Owning Layer")]
    OwningLayer,
    /// Every visible layer in the room.
    #[strum(to_string = "All Visible Layers")]
    AllVisibleLayers,
}

impl LightingLayerScope {
    /// Supported lighting layer scopes.
    pub const ALL: [Self; 2] = [Self::OwningLayer, Self::AllVisibleLayers];
}

/// Sampling style shared by authored light sources and glow.
#[derive(Clone, Copy, Debug, Default, StrumDisplay, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightStyle {
    /// Smoothly sample light falloff.
    Smooth,
    /// Quantize light sampling to a pixel grid.
    #[default]
    Pixel,
}

impl LightStyle {
    /// Supported light sampling styles.
    pub const ALL: [Self; 2] = [Self::Smooth, Self::Pixel];
}

/// Settings shared by every authored light source and glow.
#[serde_as]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightSettings {
    /// RGB light color in the normalized range.
    #[serde_as(as = "serde_with::FromInto<[f32; 3]>")]
    pub color: Vec3,
    /// Light intensity multiplier, from zero through twenty.
    pub intensity: f32,
    /// Layers this source can affect.
    pub layer_scope: LightingLayerScope,
    /// Light sampling style.
    pub style: LightStyle,
    /// World-space sampling grid size for pixel style.
    pub pixel_size: i32,
}

impl LightSettings {
    /// Validates all numeric settings without changing authored values.
    pub fn validate(&self) -> Result<(), LightSettingsValidationError> {
        if !self.color.x.is_finite() || !self.color.y.is_finite() || !self.color.z.is_finite() {
            return Err(LightSettingsValidationError::NonFiniteColor);
        }
        if !(0.0..=1.0).contains(&self.color.x)
            || !(0.0..=1.0).contains(&self.color.y)
            || !(0.0..=1.0).contains(&self.color.z)
        {
            return Err(LightSettingsValidationError::ColorOutOfRange);
        }
        if !self.intensity.is_finite() || !(0.0..=20.0).contains(&self.intensity) {
            return Err(LightSettingsValidationError::InvalidIntensity);
        }
        if !(1..=16).contains(&self.pixel_size) {
            return Err(LightSettingsValidationError::InvalidPixelSize);
        }
        Ok(())
    }

    /// Clamps settings to the same finite authoring ranges used by glow.
    pub fn normalize(&mut self) {
        self.color.x = normalized_unit(self.color.x);
        self.color.y = normalized_unit(self.color.y);
        self.color.z = normalized_unit(self.color.z);
        self.intensity = if self.intensity.is_finite() {
            self.intensity.clamp(0.0, 20.0)
        } else {
            1.0
        };
        self.pixel_size = self.pixel_size.clamp(1, 16);
    }
}

impl Reflect for LightSettings {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        vec![
            Vec3::field_info(&mut self.color, "color"),
            f32::field_info(&mut self.intensity, "intensity"),
            i32::field_info(&mut self.pixel_size, "pixel_size"),
        ]
    }
}

impl Default for LightSettings {
    fn default() -> Self {
        Self {
            color: vec3(1.0, 1.0, 1.0),
            intensity: 1.0,
            layer_scope: LightingLayerScope::default(),
            style: LightStyle::default(),
            pixel_size: 1,
        }
    }
}

/// Invalid common light authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightSettingsValidationError {
    /// One or more RGB channels are not finite.
    NonFiniteColor,
    /// An RGB channel is outside the normalized range.
    ColorOutOfRange,
    /// Intensity is non-finite or outside its supported range.
    InvalidIntensity,
    /// Pixel size is outside the supported integer range.
    InvalidPixelSize,
}

impl Display for LightSettingsValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::NonFiniteColor => "light color channels must be finite",
            Self::ColorOutOfRange => "light color channels must be between zero and one",
            Self::InvalidIntensity => "light intensity must be finite and between zero and twenty",
            Self::InvalidPixelSize => "light pixel size must be between one and sixteen",
        };
        formatter.write_str(message)
    }
}

fn normalized_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::{
        LightSettings, LightSettingsValidationError, LightStyle, LightingLayerScope,
    };
    use crate::ecs::reflect_field::Reflect;
    use bishop::prelude::vec3;

    #[test]
    fn light_source_light_settings_default_to_white_pixel_owning_layer() {
        let settings = LightSettings::default();

        assert_eq!(settings.color, vec3(1.0, 1.0, 1.0));
        assert_eq!(settings.intensity, 1.0);
        assert_eq!(settings.layer_scope, LightingLayerScope::OwningLayer);
        assert_eq!(LightStyle::default(), LightStyle::Pixel);
        assert_eq!(settings.style, LightStyle::Pixel);
        assert_eq!(settings.pixel_size, 1);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn light_source_light_settings_serialize_all_common_authoring_values() -> Result<(), ron::Error> {
        let settings = LightSettings {
            color: vec3(0.2, 0.5, 0.9),
            intensity: 3.5,
            layer_scope: LightingLayerScope::AllVisibleLayers,
            style: LightStyle::Pixel,
            pixel_size: 4,
        };

        let restored: LightSettings = ron::from_str(&ron::to_string(&settings)?)?;

        assert_eq!(restored.color, settings.color);
        assert_eq!(restored.intensity, settings.intensity);
        assert_eq!(restored.layer_scope, settings.layer_scope);
        assert_eq!(restored.style, settings.style);
        assert_eq!(restored.pixel_size, settings.pixel_size);
        Ok(())
    }

    #[test]
    fn light_settings_deserializing_without_style_uses_pixel() -> Result<(), ron::Error> {
        let settings: LightSettings = ron::from_str("(intensity: 2.0)")?;

        assert_eq!(settings.style, LightStyle::Pixel);
        Ok(())
    }

    #[test]
    fn light_settings_deserializing_explicit_smooth_preserves_smooth() -> Result<(), ron::Error> {
        let settings: LightSettings = ron::from_str("(style: smooth)")?;

        assert_eq!(settings.style, LightStyle::Smooth);
        Ok(())
    }

    #[test]
    fn light_source_light_settings_reject_non_finite_or_out_of_range_values() {
        let mut settings = LightSettings::default();
        settings.color.x = f32::NAN;
        assert_eq!(
            settings.validate(),
            Err(LightSettingsValidationError::NonFiniteColor)
        );

        settings = LightSettings::default();
        settings.intensity = -1.0;
        assert_eq!(
            settings.validate(),
            Err(LightSettingsValidationError::InvalidIntensity)
        );

        settings = LightSettings::default();
        settings.pixel_size = 0;
        assert_eq!(
            settings.validate(),
            Err(LightSettingsValidationError::InvalidPixelSize)
        );
    }

    #[test]
    fn light_source_light_settings_reflect_editable_numeric_and_color_fields() {
        let mut settings = LightSettings::default();
        let fields = settings.fields();

        assert!(fields.iter().any(|field| field.name == "color"));
        assert!(fields.iter().any(|field| field.name == "intensity"));
        assert!(fields.iter().any(|field| field.name == "pixel_size"));
    }
}
