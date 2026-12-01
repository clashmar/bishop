use crate::animation::controller::{
    AnimationControllerId, AnimationControllerRuntime, AnimationState, AnimationStateId,
    ComparisonOperator, CompiledCondition, CompiledController, CompiledTransition, ConditionValue,
    TransitionSource,
};
use crate::ecs::Animation;
use crate::ecs::reflect_field::ConditionFieldValue;
use crate::ecs::ecs::Ecs;
use crate::ecs::entity::Entity;
use std::cmp::Ordering;

/// Evaluates a bound controller for one entity after gameplay and scripts have updated its ECS.
pub fn evaluate_controller(
    animation: &mut Animation,
    controller: &CompiledController,
    ecs: &Ecs,
    entity: Entity,
) {
    if animation.controller != Some(controller.controller_id()) {
        return;
    }
    if let Err(diagnostic) = controller.validate_clips(&animation.clips) {
        animation.controller_diagnostic = Some(diagnostic);
        return;
    }

    let runtime = match animation.controller_runtime {
        Some(runtime) if runtime.controller_id == controller.controller_id() => runtime,
        Some(_) => {
            animation.controller_diagnostic = Some(controller.diagnostic(
                "runtime state belongs to a different animation controller",
            ));
            return;
        }
        None => {
            let Some(entry_state) = controller
                .definition
                .states
                .iter()
                .find(|state| state.id == controller.definition.entry_state)
            else {
                animation.controller_diagnostic = Some(controller.diagnostic(
                    "configured entry state does not exist",
                ));
                return;
            };
            if animation.controller_override {
                let runtime = runtime_for(controller.controller_id(), entry_state);
                animation.controller_runtime = Some(runtime);
                runtime
            } else {
                let runtime = runtime_for(controller.controller_id(), entry_state);
                if !animation.enter_controller_state(&entry_state.clip, runtime) {
                    animation.controller_diagnostic = Some(controller.diagnostic(format!(
                        "entry state '{}' references an unavailable animation clip",
                        entry_state.name
                    )));
                    return;
                }
                runtime
            }
        }
    };

    let Some(active_state) = controller
        .definition
        .states
        .iter()
        .find(|state| state.id == runtime.state)
    else {
        animation.controller_diagnostic = Some(controller.diagnostic(format!(
            "active state {} does not exist",
            runtime.state.0
        )));
        return;
    };

    let runtime = runtime_for(controller.controller_id(), active_state);
    animation.controller_runtime = Some(runtime);
    animation.controller_diagnostic = None;

    for source in [TransitionSource::Any, TransitionSource::State(runtime.state)] {
        for transition in controller.transitions.iter().filter(|transition| {
            transition.transition.source == source
                && (transition.transition.target != runtime.state || transition.transition.reenter)
        }) {
            if conditions_match(transition, animation, controller, ecs, entity) {
                enter_target_state(animation, controller, transition.transition.target);
                return;
            }
        }
    }

    if animation.controller_override {
        if current_override_finished(animation) {
            if !animation.resume_controller_clip(&active_state.clip) {
                animation.controller_diagnostic = Some(controller.diagnostic(format!(
                    "active state '{}' references an unavailable animation clip",
                    active_state.name
                )));
            }
        }
        return;
    }

    if animation.current.as_ref() != Some(&active_state.clip) {
        animation.current = Some(active_state.clip.clone());
    }
    animation.controller_diagnostic = None;
}

fn runtime_for(
    controller_id: AnimationControllerId,
    state: &AnimationState,
) -> AnimationControllerRuntime {
    AnimationControllerRuntime {
        controller_id,
        state: state.id,
        playback: state.playback,
    }
}

fn conditions_match(
    transition: &CompiledTransition,
    animation: &Animation,
    controller: &CompiledController,
    ecs: &Ecs,
    entity: Entity,
) -> bool {
    transition.conditions.iter().all(|condition| match condition {
        CompiledCondition::ComponentField {
            reader,
            field_name,
            operator,
            value,
            enum_type,
        } => reader(ecs, entity, field_name)
            .is_some_and(|actual| compare_values(actual, *operator, value, *enum_type)),
        CompiledCondition::ClipFinished => match transition.transition.source {
            TransitionSource::State(state_id) => controller
                .definition
                .states
                .iter()
                .find(|state| state.id == state_id)
                .and_then(|state| animation.states.get(&state.clip))
                .is_some_and(|clip_state| clip_state.finished),
            TransitionSource::Any => false,
        }
    })
}

fn compare_values(
    actual: ConditionFieldValue<'_>,
    operator: ComparisonOperator,
    expected: &ConditionValue,
    enum_type: Option<&'static str>,
) -> bool {
    match (actual, expected) {
        (ConditionFieldValue::Bool(actual), ConditionValue::Bool(expected)) => {
            compare_equality(actual, *expected, operator)
        }
        (ConditionFieldValue::I32(actual), ConditionValue::I32(expected)) => {
            compare_ordering(actual.cmp(expected), operator)
        }
        (ConditionFieldValue::F32(actual), ConditionValue::F32(expected)) => {
            compare_float(actual, *expected, operator)
        }
        (ConditionFieldValue::String(actual), ConditionValue::String(expected)) => {
            compare_equality(actual, expected.as_str(), operator)
        }
        (
            ConditionFieldValue::Enum {
                enum_type: actual_type,
                serialized_variant: actual,
            },
            ConditionValue::EnumVariant(expected),
        ) if Some(actual_type) == enum_type => {
            compare_equality(actual, expected.as_str(), operator)
        },
        _ => false,
    }
}

fn compare_equality<T: PartialEq>(actual: T, expected: T, operator: ComparisonOperator) -> bool {
    match operator {
        ComparisonOperator::Eq => actual == expected,
        ComparisonOperator::NotEq => actual != expected,
        _ => false,
    }
}

fn compare_ordering(ordering: Ordering, operator: ComparisonOperator) -> bool {
    match operator {
        ComparisonOperator::Eq => ordering == Ordering::Equal,
        ComparisonOperator::NotEq => ordering != Ordering::Equal,
        ComparisonOperator::Less => ordering == Ordering::Less,
        ComparisonOperator::LessOrEqual => ordering != Ordering::Greater,
        ComparisonOperator::Greater => ordering == Ordering::Greater,
        ComparisonOperator::GreaterOrEqual => ordering != Ordering::Less,
    }
}

fn compare_float(actual: f32, expected: f32, operator: ComparisonOperator) -> bool {
    if matches!(operator, ComparisonOperator::NotEq) {
        return actual != expected;
    }
    actual
        .partial_cmp(&expected)
        .is_some_and(|ordering| compare_ordering(ordering, operator))
}

fn current_override_finished(animation: &Animation) -> bool {
    let Some(current) = &animation.current else {
        return false;
    };
    let Some(clip) = animation.clips.get(current) else {
        return false;
    };
    !clip.looping
        && animation
            .states
            .get(current)
            .is_some_and(|state| state.finished)
}

fn enter_target_state(
    animation: &mut Animation,
    controller: &CompiledController,
    target: AnimationStateId,
) {
    let Some(state) = controller
        .definition
        .states
        .iter()
        .find(|state| state.id == target)
    else {
        animation.controller_diagnostic = Some(controller.diagnostic(format!(
            "transition target state {} does not exist",
            target.0
        )));
        return;
    };
    let runtime = runtime_for(controller.controller_id(), state);
    if !animation.enter_controller_state(&state.clip, runtime) {
        animation.controller_diagnostic = Some(controller.diagnostic(format!(
            "state '{}' references an unavailable animation clip",
            state.name
        )));
    }
}
