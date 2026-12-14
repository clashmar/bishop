use crate::ecs::reflect_field::{
    ConditionFieldType, ConditionFieldValue, Reflect as ReflectTrait,
    ReflectField as ReflectFieldTrait,
};
use crate::ecs::{Active, Ecs, Entity, Grounded};
use bishop::types::Vec2;
use ecs_component::ecs_component;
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

static CLONE_COUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[ecs_component(lua_api = false, condition_reflection)]
#[derive(Default, Serialize, Deserialize, Reflect)]
struct CloneTrackedCondition {
    active: bool,
}

impl Clone for CloneTrackedCondition {
    fn clone(&self) -> Self {
        CLONE_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            active: self.active,
        }
    }
}

#[ecs_component(lua_api = false)]
#[derive(Clone, Default, Serialize, Deserialize)]
struct PlainCondition {
    active: bool,
}

#[test]
fn component_registry_reads_reflected_values_without_cloning() {
    let mut ecs = Ecs::default();
    let entity = Entity(700);
    ecs.add_component_to_entity(entity, CloneTrackedCondition { active: false });
    CLONE_COUNT.store(0, std::sync::atomic::Ordering::Relaxed);

    let registry = CloneTrackedCondition::__component_registry();
    let Some(read_field) = registry.condition_field else {
        panic!("reflected reader should register");
    };
    let Some(schema) = registry.condition_fields else {
        panic!("reflected schema should register");
    };
    let descriptors = schema();
    assert_eq!(descriptors[0].name, "active");
    let field_name = descriptors[0].name;
    assert_eq!(
        read_field(&ecs, entity, field_name),
        Some(ConditionFieldValue::Bool(false))
    );
    assert_eq!(CLONE_COUNT.load(std::sync::atomic::Ordering::Relaxed), 0);

    let Some(component) = ecs.get_mut::<CloneTrackedCondition>(entity) else {
        panic!("inserted component should remain available");
    };
    component.active = true;
    assert_eq!(
        read_field(&ecs, entity, field_name),
        Some(ConditionFieldValue::Bool(true))
    );
    assert_eq!(CLONE_COUNT.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert_eq!(read_field(&ecs, Entity(701), field_name), None);
}

#[ecs_component(lua_api = false)]
#[derive(Clone, Default, Serialize, Deserialize, Reflect)]
struct ReflectedButNotCondition {
    active: bool,
}

#[test]
fn component_registry_omits_condition_callbacks_without_explicit_opt_in() {
    let plain_registry = PlainCondition::__component_registry();
    assert!(plain_registry.condition_field.is_none());
    assert!(plain_registry.condition_fields.is_none());

    let reflected_registry = ReflectedButNotCondition::__component_registry();
    assert!(reflected_registry.condition_field.is_none());
    assert!(reflected_registry.condition_fields.is_none());
}

#[test]
fn grounded_condition_reads_reflected_runtime_field() {
    let mut ecs = Ecs::default();
    let entity = Entity(702);
    ecs.add_component_to_entity(entity, Grounded(false));

    let registry = Grounded::__component_registry();
    let Some(read_field) = registry.condition_field else {
        panic!("Grounded reader should register");
    };
    let Some(schema) = registry.condition_fields else {
        panic!("Grounded schema should register");
    };
    let descriptors = schema();
    assert_eq!(descriptors[0].name, "grounded");
    let field_name = descriptors[0].name;
    assert_eq!(
        read_field(&ecs, entity, field_name),
        Some(ConditionFieldValue::Bool(false))
    );

    let Some(grounded) = ecs.get_mut::<Grounded>(entity) else {
        panic!("inserted component should remain available");
    };
    grounded.0 = true;
    assert_eq!(
        read_field(&ecs, entity, field_name),
        Some(ConditionFieldValue::Bool(true))
    );
}

#[test]
fn manual_reflection_components_register_supported_condition_fields() {
    let mut ecs = Ecs::default();
    let entity = Entity(703);
    ecs.add_component_to_entity(entity, Active::new(false));

    let active = Active::__component_registry();
    let Some(active_schema) = active.condition_fields else {
        panic!("Active schema should register");
    };
    let active_fields = active_schema();
    assert_eq!(active_fields[0].name, "active");
    let active_field_name = active_fields[0].name;
    let Some(active_reader) = active.condition_field else {
        panic!("Active reader should register");
    };
    assert_eq!(
        active_reader(&ecs, entity, active_field_name),
        Some(ConditionFieldValue::Bool(false))
    );
    let Some(active_component) = ecs.get_mut::<Active>(entity) else {
        panic!("inserted component should remain available");
    };
    active_component.active = true;
    assert_eq!(
        active_reader(&ecs, entity, active_field_name),
        Some(ConditionFieldValue::Bool(true))
    );
}
