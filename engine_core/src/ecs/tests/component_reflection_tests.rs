use crate::ecs::reflect_field::{
    ConditionFieldType, ConditionFieldValue, Reflect as ReflectTrait,
    ReflectField as ReflectFieldTrait,
};
use bishop::types::Vec2;
use reflect_derive::{Reflect, ReflectEnum};
use serde::{Deserialize, Serialize};

#[derive(Reflect, Serialize, Deserialize)]
struct ConditionFields {
    grounded: bool,
    lives: i32,
    speed: f32,
    label: String,
    direction: TestDirection,
    #[serde(skip)]
    position: Vec2,
}

#[derive(ReflectEnum, Serialize, Deserialize)]
#[serde(rename_all(serialize = "snake_case", deserialize = "PascalCase"))]
enum TestDirection {
    #[serde(rename(serialize = "on_floor", deserialize = "Grounded"))]
    Grounded,
    Airborne,
    #[serde(skip)]
    Unsupported,
}

#[test]
fn reflect_exposes_typed_shared_field_values_and_descriptors() {
    let mut value = ConditionFields {
        grounded: true,
        lives: 3,
        speed: 1.5,
        label: "player".to_owned(),
        direction: TestDirection::Grounded,
        position: Vec2::new(1.0, 2.0),
    };

    assert!(matches!(
        value.condition_field("grounded"),
        Some(ConditionFieldValue::Bool(true))
    ));
    assert!(matches!(
        value.condition_field("lives"),
        Some(ConditionFieldValue::I32(3))
    ));
    assert!(matches!(
        value.condition_field("speed"),
        Some(ConditionFieldValue::F32(speed)) if speed == 1.5
    ));
    assert!(matches!(
        value.condition_field("label"),
        Some(ConditionFieldValue::String("player"))
    ));

    assert!(value.condition_field("position").is_none());

    let serialized_direction = ron::to_string(&value.direction).unwrap();
    let enum_type_name = std::any::type_name::<TestDirection>();
    assert!(matches!(
        value.condition_field("direction"),
        Some(ConditionFieldValue::Enum {
            enum_type,
            serialized_variant,
        }) if enum_type == enum_type_name && serialized_variant == serialized_direction
    ));

    let inspector_fields = value.fields();
    assert!(matches!(
        &inspector_fields[4].value,
        crate::ecs::reflect_field::FieldValue::Enum(_)
    ));

    let descriptors = ConditionFields::condition_fields();
    assert_eq!(
        descriptors.iter().map(|field| field.name).collect::<Vec<_>>(),
        ["grounded", "lives", "speed", "label", "direction"]
    );
    assert_eq!(descriptors[0].value_type, ConditionFieldType::Bool);
    assert_eq!(descriptors[1].value_type, ConditionFieldType::I32);
    assert_eq!(descriptors[2].value_type, ConditionFieldType::F32);
    assert_eq!(descriptors[3].value_type, ConditionFieldType::String);
    assert!(matches!(
        &descriptors[4].value_type,
        ConditionFieldType::Enum {
            serialized_variants,
            ..
        } if serialized_variants == &["on_floor", "airborne"]
    ));

    let unsupported = TestDirection::Unsupported;
    assert!(unsupported.condition_value().is_none());

    let airborne = TestDirection::Airborne;
    let serialized_airborne = ron::to_string(&airborne).unwrap();
    assert!(matches!(
        airborne.condition_value(),
        Some(ConditionFieldValue::Enum {
            serialized_variant,
            ..
        }) if serialized_variant == serialized_airborne
    ));
}
