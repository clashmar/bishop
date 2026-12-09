use super::{
    AreaLight, AreaLightValidationError, LightSettings, LightSettingsValidationError, LightStyle, LightingLayerScope, ShadowSettings,
    ShadowSettingsValidationError, SpotLight, SpotLightValidationError,
};
use crate::ecs::component_registry::{COMPONENTS, public_lua_components};
use crate::ecs::comp_type_name;
use crate::ecs::reflect_field::Reflect;
use crate::ecs::{Ecs, Glow, PointLight};
use bishop::prelude::{vec2, vec3};

#[test]
fn light_source_spot_light_defaults_validate_serialize_and_register() -> Result<(), ron::Error> {
    let mut spot = SpotLight::default();
    assert_eq!(spot.offset, vec2(0.0, 0.0));
    assert_eq!(spot.direction, vec2(1.0, 0.0));
    assert_eq!(spot.range, 64.0);
    assert_eq!(spot.inner_angle_degrees, 20.0);
    assert_eq!(spot.outer_angle_degrees, 40.0);
    assert_eq!(spot.shadow.softness, 0.0);
    assert_eq!(spot.settings.style, LightStyle::Pixel);
    assert!(spot.validate().is_ok());

    spot.settings = LightSettings {
        color: vec3(0.2, 0.5, 0.9),
        intensity: 2.5,
        layer_scope: LightingLayerScope::AllVisibleLayers,
        style: LightStyle::Pixel,
        pixel_size: 3,
    };
    spot.shadow = ShadowSettings {
        softness: 4.0,
        ..ShadowSettings::default()
    };
    let restored: SpotLight = ron::from_str(&ron::to_string(&spot)?)?;
    assert_eq!(restored.settings.color, spot.settings.color);
    assert_eq!(restored.settings.layer_scope, LightingLayerScope::AllVisibleLayers);
    assert_eq!(restored.shadow.softness, 4.0);
    assert!(COMPONENTS.iter().any(|entry| entry.type_name == comp_type_name::<SpotLight>()));

    let fields = spot.fields();
    for name in ["offset", "direction", "range", "inner_angle_degrees", "color", "softness"] {
        assert!(fields.iter().any(|field| field.name == name), "missing {name}");
    }
    Ok(())
}

#[test]
fn light_source_spot_light_rejects_invalid_direction_range_and_cone_order() {
    let invalid_direction = SpotLight {
        direction: vec2(0.0, 0.0),
        ..SpotLight::default()
    };
    assert_eq!(
        invalid_direction.validate(),
        Err(SpotLightValidationError::InvalidDirection)
    );

    let invalid_range = SpotLight {
        range: 0.0,
        ..SpotLight::default()
    };
    assert_eq!(
        invalid_range.validate(),
        Err(SpotLightValidationError::InvalidRange)
    );

    let invalid_cone = SpotLight {
        inner_angle_degrees: 40.1,
        ..SpotLight::default()
    };
    assert_eq!(
        invalid_cone.validate(),
        Err(SpotLightValidationError::InvalidConeAngles)
    );
}

#[test]
fn light_source_area_light_defaults_and_serializes_shape_and_shadow_settings() -> Result<(), ron::Error> {
    let mut area = AreaLight::default();
    assert_eq!(area.width, 16.0);
    assert_eq!(area.height, 16.0);
    assert_eq!(area.range, 64.0);
    assert_eq!(area.rotation_degrees, 0.0);
    assert_eq!(area.settings.style, LightStyle::Pixel);
    assert!(area.validate().is_ok());

    area.width = 96.0;
    area.rotation_degrees = 45.0;
    area.settings.intensity = 4.0;
    area.shadow.softness = 8.0;
    let restored: AreaLight = ron::from_str(&ron::to_string(&area)?)?;
    assert_eq!(restored.width, area.width);
    assert_eq!(restored.rotation_degrees, area.rotation_degrees);
    assert_eq!(restored.settings.intensity, 4.0);
    assert_eq!(restored.shadow.softness, 8.0);
    assert!(COMPONENTS.iter().any(|entry| entry.type_name == comp_type_name::<AreaLight>()));

    let fields = area.fields();
    for name in ["offset", "width", "height", "rotation_degrees", "softness"] {
        assert!(fields.iter().any(|field| field.name == name), "missing {name}");
    }
    Ok(())
}

#[test]
fn light_source_nested_settings_survive_ecs_serialization() -> Result<(), ron::Error> {
    let point = PointLight {
        settings: LightSettings {
            color: vec3(0.25, 0.5, 0.75),
            intensity: 2.0,
            ..Default::default()
        },
        shadow: ShadowSettings {
            softness: 7.0,
            ..ShadowSettings::default()
        },
        ..Default::default()
    };
    let glow = Glow {
        settings: LightSettings {
            color: vec3(0.9, 0.8, 0.7),
            intensity: 3.0,
            ..Default::default()
        },
        halo_spread: 12.0,
    };
    let mut ecs = Ecs::default();
    let entity = ecs.create_entity().with(point).with(glow.clone()).finish();

    let serialized = ron::to_string(&ecs)?;
    let restored: Ecs = ron::from_str(&serialized)?;
    let restored_point = restored.get::<PointLight>(entity).unwrap();
    let restored_glow = restored.get::<Glow>(entity).unwrap();

    assert_eq!(restored_point.settings.color, point.settings.color);
    assert_eq!(restored_point.settings.intensity, point.settings.intensity);
    assert_eq!(restored_point.shadow.softness, point.shadow.softness);
    assert_eq!(restored_glow.settings.color, glow.settings.color);
    assert_eq!(restored_glow.settings.intensity, glow.settings.intensity);
    assert_eq!(restored_glow.halo_spread, glow.halo_spread);
    Ok(())
}

#[test]
fn light_source_authored_light_lua_schemas_expose_shared_settings_types() {
    let public_components = public_lua_components().collect::<Vec<_>>();
    let expected = ["PointLight", "SpotLight", "AreaLight", "Glow"];

    for type_name in expected {
        assert!(
            public_components.iter().any(|entry| entry.type_name == type_name),
            "missing public Lua component {type_name}"
        );
    }

    for type_name in ["PointLight", "SpotLight", "AreaLight"] {
        let entry = public_components
            .iter()
            .find(|entry| entry.type_name == type_name)
            .unwrap();
        let schema = (entry.lua_schema)();
        assert!(schema.contains(&("settings", "LightSettings")));
        assert!(schema.contains(&("shadow", "ShadowSettings")));
    }

    let glow = public_components
        .iter()
        .find(|entry| entry.type_name == "Glow")
        .unwrap();
    assert!((glow.lua_schema)().contains(&("settings", "LightSettings")));
    assert!(!COMPONENTS
        .iter()
        .any(|entry| entry.type_name == "ShadowSettings"));
}

#[test]
fn light_source_area_light_rejects_invalid_dimensions_and_common_settings() {
    let invalid_dimensions = AreaLight {
        width: f32::INFINITY,
        ..AreaLight::default()
    };
    assert_eq!(
        invalid_dimensions.validate(),
        Err(AreaLightValidationError::InvalidDimensions)
    );

    let mut area = AreaLight::default();
    area.settings.intensity = -1.0;
    assert_eq!(
        area.validate(),
        Err(AreaLightValidationError::LightSettings(
            LightSettingsValidationError::InvalidIntensity
        ))
    );

    area = AreaLight::default();
    area.shadow.softness = -1.0;
    assert_eq!(
        area.validate(),
        Err(AreaLightValidationError::ShadowSettings(
            ShadowSettingsValidationError::InvalidSoftness
        ))
    );
}
