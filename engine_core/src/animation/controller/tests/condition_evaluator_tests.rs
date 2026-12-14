use super::evaluator_fixtures::*;
use super::*;
use crate::ecs::component::comp_type_name;
use crate::ecs::component_registry::COMPONENTS;
use crate::ecs::{Ecs, Entity};
use crate::ecs::reflect_field::Reflect as ReflectTrait;

#[test]
fn evaluator_compares_bool_integer_float_string_and_enum_conditions(
) -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        ("active", ComparisonOperator::Eq, ConditionValue::Bool(true)),
        ("lives", ComparisonOperator::Greater, ConditionValue::I32(4)),
        ("speed", ComparisonOperator::GreaterOrEqual, ConditionValue::F32(2.5)),
        (
            "label",
            ComparisonOperator::Eq,
            ConditionValue::String("ready".to_owned()),
        ),
        (
            "mode",
            ComparisonOperator::Eq,
            ConditionValue::EnumVariant("active".to_owned()),
        ),
    ];
    let (ecs, entity) = fixture_entity();

    for (index, (field, operator, value)) in cases.into_iter().enumerate() {
        let id = AnimationControllerId(820 + index);
        let mut definition = base_definition();
        definition.transitions.push(state_transition(
            AnimationTransitionId(index as u32 + 1),
            AnimationStateId(1),
            AnimationStateId(2),
            vec![component_condition(field, operator, value)],
            false,
        ));
        let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
        let mut animation = animation(id);

        evaluate_controller(&mut animation, &controller, &ecs, entity);

        assert_eq!(animation.current, Some(ClipId::Run), "field {field}");
        assert_eq!(
            animation.controller_runtime.map(|runtime| runtime.state),
            Some(AnimationStateId(2))
        );
    }

    Ok(())
}

#[test]
fn condition_reader_observes_latest_ecs_value() -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(839);
    let (mut ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(2),
        vec![component_condition(
            "active",
            ComparisonOperator::Eq,
            ConditionValue::Bool(false),
        )],
        false,
    ));
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);

    evaluate_controller(&mut animation, &controller, &ecs, entity);
    assert_eq!(animation.current, Some(ClipId::Idle));
    ecs.get_mut::<ConditionFixture>(entity)
        .expect("condition component exists")
        .active = false;
    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Run));
    Ok(())
}

#[test]
fn absent_condition_component_evaluates_false() -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(832);
    let ecs = Ecs::default();
    let entity = Entity(811);
    let mut definition = base_definition();
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(2),
        vec![component_condition(
            "active",
            ComparisonOperator::Eq,
            ConditionValue::Bool(true),
        )],
        false,
    ));
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Idle));
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(1))
    );
    Ok(())
}

#[test]
fn controller_rejects_invalid_condition_references_and_values(
) -> Result<(), Box<dyn std::error::Error>> {
    let invalid_conditions = [
        TransitionCondition::ComponentField {
            component_type: "missing::Component".to_owned(),
            field_name: "active".to_owned(),
            operator: ComparisonOperator::Eq,
            value: ConditionValue::Bool(true),
        },
        component_condition("missing", ComparisonOperator::Eq, ConditionValue::Bool(true)),
        component_condition("active", ComparisonOperator::Greater, ConditionValue::Bool(true)),
        component_condition("lives", ComparisonOperator::Eq, ConditionValue::Bool(true)),
        component_condition(
            "mode",
            ComparisonOperator::Eq,
            ConditionValue::EnumVariant("missing".to_owned()),
        ),
    ];

    for (index, condition) in invalid_conditions.into_iter().enumerate() {
        let id = AnimationControllerId(840 + index);
        let mut definition = base_definition();
        definition.transitions.push(state_transition(
            AnimationTransitionId(index as u32 + 1),
            AnimationStateId(1),
            AnimationStateId(2),
            vec![condition],
            false,
        ));
        let (asset_registry, resource_path, source) =
            super::super::loader_tests::register_controller(id, &definition)?;
        let mut manager = AnimationControllerManager::default();
        let Err(diagnostic) = manager.get_or_load(id, &asset_registry, Some(&source)) else {
            return Err("invalid condition unexpectedly compiled".into());
        };

        assert_eq!(
            diagnostic.resource_path.as_deref(),
            Some(resource_path.as_path())
        );
    }

    Ok(())
}

#[test]
fn controller_rejects_components_without_condition_reflection(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(852);
    let mut definition = base_definition();
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(2),
        vec![TransitionCondition::ComponentField {
            component_type: comp_type_name::<UnreflectedConditionFixture>().to_owned(),
            field_name: "active".to_owned(),
            operator: ComparisonOperator::Eq,
            value: ConditionValue::Bool(true),
        }],
        false,
    ));
    let (registry, _, source) = super::super::loader_tests::register_controller(id, &definition)?;
    let mut manager = AnimationControllerManager::default();

    let Err(diagnostic) = manager.get_or_load(id, &registry, Some(&source)) else {
        return Err("component without condition reflection unexpectedly compiled".into());
    };
    assert!(diagnostic.message.contains("does not expose condition fields"));
    Ok(())
}

#[test]
fn controller_compilation_uses_opt_in_component_condition_callbacks() {
    let Some(registry) = COMPONENTS
        .iter()
        .find(|registry| registry.type_name == comp_type_name::<ConditionFixture>())
    else {
        panic!("condition fixture is registered");
    };
    assert!(registry.condition_field.is_some());
    assert!(registry.condition_fields.is_some());
    assert!(ConditionFixture::condition_fields()
        .iter()
        .any(|field| field.name == "active"));
}
