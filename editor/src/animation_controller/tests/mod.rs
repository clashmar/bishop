mod document_tests;
mod graph_geometry_tests;
mod interaction_tests;
mod property_edit_tests;
mod selection_tests;
mod validation_tests;
mod shared_chrome_tests;

use engine_core::animation::controller::{
    AnimationController, AnimationState, AnimationStateId, AnimationTransition,
    AnimationTransitionId, ComparisonOperator, ConditionValue, ControllerNodePosition,
    ControllerPlayback, TransitionCondition, TransitionSource,
};
use engine_core::animation::ClipId;
use engine_core::ecs::component_registry::COMPONENTS;
use engine_core::ecs::reflect_field::ConditionFieldType;

pub(super) fn reflected_bool_condition(value: bool) -> TransitionCondition {
    let (component_type, field_name) = COMPONENTS
        .iter()
        .find_map(|component| {
            component.condition_field?;
            let schema = (component.condition_fields?)();
            schema
                .iter()
                .find(|field| field.value_type == ConditionFieldType::Bool)
                .map(|field| (component.type_name, field.name))
        })
        .expect("at least one condition-reflectable component exposes a boolean field");
    TransitionCondition::ComponentField {
        component_type: component_type.to_owned(),
        field_name: field_name.to_owned(),
        operator: ComparisonOperator::Eq,
        value: ConditionValue::Bool(value),
    }
}

pub(super) fn graph_fixture() -> AnimationController {
    AnimationController {
        entry_state: AnimationStateId(0),
        any_state_position: ControllerNodePosition { x: -320.0, y: 0.0 },
        states: vec![
            AnimationState {
                id: AnimationStateId(0),
                clip: ClipId::Idle,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 0.0, y: 0.0 },
            },
            AnimationState {
                id: AnimationStateId(1),
                clip: ClipId::Run,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 320.0, y: 0.0 },
            },
        ],
        transitions: vec![AnimationTransition {
            id: AnimationTransitionId(4),
            source: TransitionSource::State(AnimationStateId(0)),
            target: AnimationStateId(1),
            conditions: Vec::new(),
            reenter: false,
        }],
    }
}
