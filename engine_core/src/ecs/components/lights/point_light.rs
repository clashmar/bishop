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

/// An entity-relative point light source.
#[ecs_component]
#[serde_as]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PointLight {
    /// Position offset from the owning entity.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub offset: Vec2,
    /// Shared color, intensity, layer, and sampling settings.
    pub settings: LightSettings,
    /// Shadow filtering settings. Zero softness retains hard shadows.
    pub shadow: ShadowSettings,
    /// Light radius in world units.
    pub radius: f32,
    /// Falloff exponent.
    pub attenuation: f32,
}

impl PointLight {
    /// Validates all authored parameters without changing them.
    pub fn validate(&self) -> Result<(), PointLightValidationError> {
        if !self.offset.x.is_finite() || !self.offset.y.is_finite() {
            return Err(PointLightValidationError::NonFiniteOffset);
        }
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(PointLightValidationError::InvalidRadius);
        }
        if !self.attenuation.is_finite() || self.attenuation < 0.0 {
            return Err(PointLightValidationError::InvalidAttenuation);
        }
        self.settings
            .validate()
            .map_err(PointLightValidationError::LightSettings)?;
        self.shadow
            .validate()
            .map_err(PointLightValidationError::ShadowSettings)?;
        Ok(())
    }
}

impl Reflect for PointLight {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        let mut fields = vec![
            Vec2::field_info(&mut self.offset, "offset"),
            f32::field_info(&mut self.radius, "radius"),
            f32::field_info(&mut self.attenuation, "attenuation"),
        ];
        fields.extend(self.settings.fields());
        fields.extend(self.shadow.fields());
        fields
    }
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            offset: vec2(0.0, 0.0),
            settings: LightSettings::default(),
            shadow: ShadowSettings::default(),
            radius: 64.0,
            attenuation: 1.0,
        }
    }
}

/// Invalid point-light authoring data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointLightValidationError {
    /// The light offset must be finite.
    NonFiniteOffset,
    /// The light radius must be finite and positive.
    InvalidRadius,
    /// Attenuation must be finite and non-negative.
    InvalidAttenuation,
    /// Shared color, intensity, or sampling settings are invalid.
    LightSettings(LightSettingsValidationError),
    /// Shadow settings are invalid.
    ShadowSettings(ShadowSettingsValidationError),
}

impl Display for PointLightValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteOffset => formatter.write_str("point-light offset must be finite"),
            Self::InvalidRadius => formatter.write_str("point-light radius must be finite and positive"),
            Self::InvalidAttenuation => {
                formatter.write_str("point-light attenuation must be finite and non-negative")
            }
            Self::LightSettings(error) => Display::fmt(error, formatter),
            Self::ShadowSettings(error) => Display::fmt(error, formatter),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PointLight, PointLightValidationError};
    use crate::ecs::component_registry::COMPONENTS;
    use crate::ecs::comp_type_name;
    use crate::ecs::components::{
        LightSettings, LightSettingsValidationError, LightStyle, LightingLayerScope,
        ShadowSettings,
    };
    use crate::ecs::reflect_field::Reflect;
    use bishop::prelude::vec2;

    #[test]
    fn light_source_point_light_default_uses_common_settings_and_hard_shadows() {
        let light = PointLight::default();

        assert_eq!(light.offset, vec2(0.0, 0.0));
        assert_eq!(light.radius, 64.0);
        assert_eq!(light.attenuation, 1.0);
        assert_eq!(light.settings.layer_scope, LightingLayerScope::OwningLayer);
        assert_eq!(light.settings.style, LightStyle::Pixel);
        assert_eq!(light.settings.intensity, 1.0);
        assert_eq!(light.shadow.softness, 0.0);
        assert!(light.validate().is_ok());
    }

    #[test]
    fn light_source_point_light_round_trips_common_and_source_specific_settings() -> Result<(), ron::Error> {
        let light = PointLight {
            offset: vec2(2.5, -3.0),
            settings: LightSettings {
                color: bishop::prelude::vec3(0.2, 0.5, 0.9),
                intensity: 1.7,
                layer_scope: LightingLayerScope::AllVisibleLayers,
                style: LightStyle::Pixel,
                pixel_size: 4,
            },
            shadow: ShadowSettings {
                softness: 2.25,
                ..ShadowSettings::default()
            },
            radius: 120.0,
            attenuation: 2.5,
        };

        let restored: PointLight = ron::from_str(&ron::to_string(&light)?)?;

        assert_eq!(restored.offset, light.offset);
        assert_eq!(restored.settings.color, light.settings.color);
        assert_eq!(restored.settings.intensity, light.settings.intensity);
        assert_eq!(restored.settings.layer_scope, light.settings.layer_scope);
        assert_eq!(restored.settings.style, light.settings.style);
        assert_eq!(restored.settings.pixel_size, light.settings.pixel_size);
        assert_eq!(restored.shadow.softness, light.shadow.softness);
        assert_eq!(restored.radius, light.radius);
        assert_eq!(restored.attenuation, light.attenuation);
        Ok(())
    }

    #[test]
    fn light_source_point_light_validation_rejects_invalid_range_and_settings() {
        let invalid_radius = PointLight {
            radius: f32::INFINITY,
            ..PointLight::default()
        };
        assert_eq!(
            invalid_radius.validate(),
            Err(PointLightValidationError::InvalidRadius)
        );

        let invalid_settings = PointLight {
            settings: LightSettings {
                intensity: f32::NAN,
                ..LightSettings::default()
            },
            ..PointLight::default()
        };
        assert_eq!(
            invalid_settings.validate(),
            Err(PointLightValidationError::LightSettings(
                LightSettingsValidationError::InvalidIntensity
            ))
        );
    }

    #[test]
    fn light_source_point_light_is_registered_and_reflects_nested_settings() {
        assert!(COMPONENTS
            .iter()
            .any(|component| component.type_name == comp_type_name::<PointLight>()));

        let mut light = PointLight::default();
        let fields = light.fields();
        for name in ["offset", "radius", "attenuation", "color", "intensity", "softness"] {
            assert!(fields.iter().any(|field| field.name == name), "missing {name}");
        }
    }
}
