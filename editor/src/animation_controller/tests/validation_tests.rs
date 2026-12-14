use super::{graph_fixture, reflected_bool_condition};
use crate::animation_controller::validation::validate_controller;
use engine_core::animation::controller::{
    AnimationControllerId, AnimationStateId, AnimationTransitionId, ComparisonOperator,
    ConditionValue, TransitionCondition, TransitionSource, AnimationControllerValidationLocation,
};
use engine_core::ecs::{Animation, Ecs, Entity};
use std::collections::HashMap;

fn active_condition() -> TransitionCondition {
    reflected_bool_condition(true)
}

fn validated_fixture() -> engine_core::animation::controller::AnimationController {
    let mut controller = graph_fixture();
    controller.transitions[0].conditions.push(active_condition());
    controller
}

fn validation_locations(
    controller: &engine_core::animation::controller::AnimationController,
) -> Vec<AnimationControllerValidationLocation> {
    validate_controller(AnimationControllerId(1), controller, &Ecs::default())
        .into_iter()
        .map(|issue| issue.location)
        .collect()
}

#[test]
fn animation_controller_validation_locates_invalid_entry_state_and_references() {
    let mut controller = validated_fixture();
    controller.entry_state = AnimationStateId(99);
    controller.transitions[0].source = TransitionSource::State(AnimationStateId(98));
    controller.transitions[0].target = AnimationStateId(97);

    let locations = validation_locations(&controller);

    assert!(locations.contains(&AnimationControllerValidationLocation::EntryState));
    assert!(locations.contains(&AnimationControllerValidationLocation::TransitionSource(
        AnimationTransitionId(4)
    )));
    assert!(locations.contains(&AnimationControllerValidationLocation::TransitionTarget(
        AnimationTransitionId(4)
    )));
}

#[test]
fn animation_controller_validation_locates_duplicate_ids() {
    let mut controller = validated_fixture();
    controller.states[1].id = controller.states[0].id;
    controller.transitions.push(controller.transitions[0].clone());

    let locations = validation_locations(&controller);

    assert!(locations.contains(&AnimationControllerValidationLocation::State(
        AnimationStateId(0)
    )));
    assert!(locations.contains(&AnimationControllerValidationLocation::Transition(
        AnimationTransitionId(4)
    )));
}

#[test]
fn animation_controller_validation_allows_unconditional_transitions() {
    let mut controller = validated_fixture();
    controller.transitions[0].conditions.clear();

    let locations = validation_locations(&controller);

    assert!(!locations.contains(&AnimationControllerValidationLocation::Transition(
        AnimationTransitionId(4)
    )));
}

#[test]
fn animation_controller_validation_locates_unsupported_condition_component_and_field() {
    let mut controller = validated_fixture();
    let mut unknown_component = active_condition();
    let mut unknown_field = active_condition();
    if let TransitionCondition::ComponentField {
        component_type, ..
    } = &mut unknown_component
    {
        *component_type = "NotRegistered".to_owned();
    }
    if let TransitionCondition::ComponentField { field_name, .. } = &mut unknown_field {
        *field_name = format!("missing-{field_name}");
    }
    controller.transitions[0].conditions[0] = unknown_component;
    controller.transitions[0].conditions.push(unknown_field);

    let locations = validation_locations(&controller);

    assert!(locations.contains(&AnimationControllerValidationLocation::ConditionComponent {
        transition_id: AnimationTransitionId(4),
        condition_index: 0,
    }));
    assert!(locations.contains(&AnimationControllerValidationLocation::ConditionField {
        transition_id: AnimationTransitionId(4),
        condition_index: 1,
    }));
}

#[test]
fn animation_controller_validation_locates_unsupported_condition_operands() {
    let mut controller = validated_fixture();
    let mut condition = active_condition();
    if let TransitionCondition::ComponentField { operator, .. } = &mut condition {
        *operator = ComparisonOperator::Greater;
    }
    controller.transitions[0].conditions[0] = condition;

    let locations = validation_locations(&controller);

    assert!(locations.contains(&AnimationControllerValidationLocation::ConditionOperand {
        transition_id: AnimationTransitionId(4),
        condition_index: 0,
    }));
}

#[test]
fn animation_controller_validation_locates_wrong_condition_value_types() {
    let mut controller = validated_fixture();
    let mut condition = active_condition();
    if let TransitionCondition::ComponentField { value, .. } = &mut condition {
        *value = ConditionValue::I32(1);
    }
    controller.transitions[0].conditions[0] = condition;

    let locations = validation_locations(&controller);

    assert!(locations.contains(&AnimationControllerValidationLocation::ConditionOperand {
        transition_id: AnimationTransitionId(4),
        condition_index: 0,
    }));
}

#[test]
fn animation_controller_validation_locates_invalid_clip_finished_usage() {
    let mut controller = validated_fixture();
    controller.transitions[0].source = TransitionSource::Any;
    controller.transitions[0].conditions[0] = TransitionCondition::ClipFinished;

    let locations = validation_locations(&controller);

    assert!(locations.contains(&AnimationControllerValidationLocation::Condition {
        transition_id: AnimationTransitionId(4),
        condition_index: 0,
    }));
}

#[test]
fn animation_controller_validation_requires_once_playback_for_clip_finished() {
    let mut controller = validated_fixture();
    controller.transitions[0].conditions[0] = TransitionCondition::ClipFinished;

    let locations = validation_locations(&controller);
    assert!(locations.contains(&AnimationControllerValidationLocation::Condition {
        transition_id: AnimationTransitionId(4),
        condition_index: 0,
    }));

    controller.states[0].playback = engine_core::animation::controller::ControllerPlayback::Once;
    assert!(!validation_locations(&controller).contains(
        &AnimationControllerValidationLocation::Condition {
            transition_id: AnimationTransitionId(4),
            condition_index: 0,
        }
    ));
}

#[test]
fn animation_controller_validation_locates_missing_entity_clip_references() {
    let controller = validated_fixture();
    let controller_id = AnimationControllerId(7);
    let entity = Entity(3);
    let mut ecs = Ecs::default();
    ecs.get_store_mut::<Animation>().insert(
        entity,
        Animation {
            controller: Some(controller_id),
            clips: HashMap::new(),
            ..Default::default()
        },
    );

    let issues = validate_controller(controller_id, &controller, &ecs);

    assert!(issues.iter().any(|issue| {
        issue.location == AnimationControllerValidationLocation::StateClip(AnimationStateId(0))
            && issue.message.contains("Idle")
    }));
}
