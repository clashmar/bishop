use super::model::{
    AnimationController, AnimationStateId, AnimationTransitionId, ComparisonOperator,
    ConditionValue, ControllerPlayback, TransitionCondition, TransitionSource,
};
use crate::ecs::component_registry::COMPONENTS;
use crate::ecs::reflect_field::ConditionFieldType;
use std::collections::HashSet;

/// Identifies the controller-model location responsible for a validation issue.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnimationControllerValidationLocation {
    /// The controller-wide invariant is invalid.
    Controller,
    /// The configured entry state reference is invalid.
    EntryState,
    /// A state definition is invalid.
    State(AnimationStateId),
    /// An entity using this controller does not provide the state's clip.
    StateClip(AnimationStateId),
    /// A transition definition is invalid.
    Transition(AnimationTransitionId),
    /// A transition source reference is invalid.
    TransitionSource(AnimationTransitionId),
    /// A transition target reference is invalid.
    TransitionTarget(AnimationTransitionId),
    /// A transition condition is invalid.
    Condition {
        /// Transition containing the condition.
        transition_id: AnimationTransitionId,
        /// Zero-based condition position.
        condition_index: usize,
    },
    /// A condition's component type is unavailable to reflection.
    ConditionComponent {
        /// Transition containing the condition.
        transition_id: AnimationTransitionId,
        /// Zero-based condition position.
        condition_index: usize,
    },
    /// A condition's reflected field is unavailable.
    ConditionField {
        /// Transition containing the condition.
        transition_id: AnimationTransitionId,
        /// Zero-based condition position.
        condition_index: usize,
    },
    /// A condition's operator or value does not match its reflected field.
    ConditionOperand {
        /// Transition containing the condition.
        transition_id: AnimationTransitionId,
        /// Zero-based condition position.
        condition_index: usize,
    },
}

/// One controller validation error and its owning model location.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnimationControllerValidationIssue {
    /// Model location that should be highlighted by authoring tools.
    pub location: AnimationControllerValidationLocation,
    /// Human-readable reason the model is invalid.
    pub message: String,
}

impl AnimationControllerValidationIssue {
    /// Creates a validation issue for one model location.
    pub fn new(location: AnimationControllerValidationLocation, message: impl Into<String>) -> Self {
        Self {
            location,
            message: message.into(),
        }
    }
}

/// Validates controller structure and typed condition operands.
pub fn validate_animation_controller(
    definition: &AnimationController,
) -> Vec<AnimationControllerValidationIssue> {
    let mut issues = Vec::new();
    let mut state_ids = HashSet::with_capacity(definition.states.len());
    for state in &definition.states {
        if !state_ids.insert(state.id) {
            issues.push(issue(
                AnimationControllerValidationLocation::State(state.id),
                format!("duplicate state id {}", state.id.0),
            ));
        }
    }

    if !state_ids.contains(&definition.entry_state) {
        issues.push(issue(
            AnimationControllerValidationLocation::EntryState,
            format!("entry state {} does not exist", definition.entry_state.0),
        ));
    }

    let mut transition_ids = HashSet::with_capacity(definition.transitions.len());
    for transition in &definition.transitions {
        if !transition_ids.insert(transition.id) {
            issues.push(issue(
                AnimationControllerValidationLocation::Transition(transition.id),
                format!("duplicate transition id {}", transition.id.0),
            ));
        }
        let source_state = match transition.source {
            TransitionSource::Any => None,
            TransitionSource::State(source_id) => {
                let state = definition.states.iter().find(|state| state.id == source_id);
                if state.is_some() {
                    if transition.target == source_id && !transition.reenter {
                        issues.push(issue(
                            AnimationControllerValidationLocation::Transition(transition.id),
                            "self-transition must enable re-entry",
                        ));
                    }
                } else {
                    issues.push(issue(
                        AnimationControllerValidationLocation::TransitionSource(transition.id),
                        format!("transition source state {} does not exist", source_id.0),
                    ));
                }
                state
            }
        };

        if !state_ids.contains(&transition.target) {
            issues.push(issue(
                AnimationControllerValidationLocation::TransitionTarget(transition.id),
                format!("transition target state {} does not exist", transition.target.0),
            ));
        }

        for (condition_index, condition) in transition.conditions.iter().enumerate() {
            let location = AnimationControllerValidationLocation::Condition {
                transition_id: transition.id,
                condition_index,
            };
            match condition {
                TransitionCondition::ClipFinished => match transition.source {
                    TransitionSource::Any => issues.push(issue(
                        location,
                        "ClipFinished requires a state-local source",
                    )),
                    TransitionSource::State(_) => {
                        if source_state.is_some_and(|state| state.playback != ControllerPlayback::Once) {
                            issues.push(issue(
                                location,
                                "ClipFinished requires a one-shot source state",
                            ));
                        }
                    }
                },
                TransitionCondition::ComponentField {
                    component_type,
                    field_name,
                    operator,
                    value,
                } => {
                    let Some(registry) = COMPONENTS
                        .iter()
                        .find(|registry| registry.type_name == component_type)
                    else {
                        issues.push(issue(
                            AnimationControllerValidationLocation::ConditionComponent {
                                transition_id: transition.id,
                                condition_index,
                            },
                            format!("condition references unregistered component '{component_type}'"),
                        ));
                        continue;
                    };
                    let Some(schema) = registry.condition_fields.filter(|_| registry.condition_field.is_some()) else {
                        issues.push(issue(
                            AnimationControllerValidationLocation::ConditionComponent {
                                transition_id: transition.id,
                                condition_index,
                            },
                            format!("component '{component_type}' does not expose condition fields"),
                        ));
                        continue;
                    };
                    let Some(field) = schema().iter().find(|field| field.name == field_name) else {
                        issues.push(issue(
                            AnimationControllerValidationLocation::ConditionField {
                                transition_id: transition.id,
                                condition_index,
                            },
                            format!("component '{component_type}' has no condition field '{field_name}'"),
                        ));
                        continue;
                    };
                    if !valid_operand(field.value_type, *operator, value) {
                        issues.push(issue(
                            AnimationControllerValidationLocation::ConditionOperand {
                                transition_id: transition.id,
                                condition_index,
                            },
                            format!(
                                "condition for '{component_type}.{field_name}' has an unsupported operator or value"
                            ),
                        ));
                    }
                }
            }
        }
    }

    issues
}

fn valid_operand(
    field_type: ConditionFieldType,
    operator: ComparisonOperator,
    value: &ConditionValue,
) -> bool {
    match (field_type, value) {
        (ConditionFieldType::Bool, ConditionValue::Bool(_))
        | (ConditionFieldType::String, ConditionValue::String(_)) => {
            matches!(operator, ComparisonOperator::Eq | ComparisonOperator::NotEq)
        }
        (ConditionFieldType::I32, ConditionValue::I32(_))
        | (ConditionFieldType::F32, ConditionValue::F32(_)) => true,
        (
            ConditionFieldType::Enum {
                serialized_variants, ..
            },
            ConditionValue::EnumVariant(variant),
        ) => {
            matches!(operator, ComparisonOperator::Eq | ComparisonOperator::NotEq)
                && serialized_variants.contains(&variant.as_str())
        }
        _ => false,
    }
}

fn issue(
    location: AnimationControllerValidationLocation,
    message: impl Into<String>,
) -> AnimationControllerValidationIssue {
    AnimationControllerValidationIssue::new(location, message)
}
