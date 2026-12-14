use engine_core::animation::ClipId;
use engine_core::animation::controller::{
    AnimationController, AnimationStateId, AnimationTransitionId, ComparisonOperator,
    ConditionValue, ControllerPlayback, TransitionCondition, TransitionSource,
};
use std::fmt;

/// One persistent property change for a selected controller state or transition.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ControllerPropertyEdit {
    /// Changes the state's direct clip reference.
    StateClip {
        /// State being edited.
        state_id: AnimationStateId,
        /// Replacement clip identifier.
        value: ClipId,
    },
    /// Changes the state's playback policy.
    StatePlayback {
        /// State being edited.
        state_id: AnimationStateId,
        /// Replacement playback policy.
        value: ControllerPlayback,
    },
    /// Changes a transition's source.
    TransitionSource {
        /// Transition being edited.
        transition_id: AnimationTransitionId,
        /// Replacement transition source.
        value: TransitionSource,
    },
    /// Changes a transition's destination.
    TransitionTarget {
        /// Transition being edited.
        transition_id: AnimationTransitionId,
        /// Replacement destination state.
        value: AnimationStateId,
    },
    /// Changes a transition's re-entry policy.
    TransitionReentry {
        /// Transition being edited.
        transition_id: AnimationTransitionId,
        /// Whether the transition can re-enter its current state.
        value: bool,
    },
    /// Moves a transition to a zero-based priority index.
    TransitionPriority {
        /// Transition being reordered.
        transition_id: AnimationTransitionId,
        /// Desired zero-based index.
        index: usize,
    },
    /// Replaces the ordered AND condition list.
    TransitionConditions {
        /// Transition whose conditions are being replaced.
        transition_id: AnimationTransitionId,
        /// Ordered conditions evaluated together.
        value: Vec<TransitionCondition>,
    },
    /// Replaces one condition operand while preserving its reflected field.
    ConditionOperand {
        /// Transition containing the condition.
        transition_id: AnimationTransitionId,
        /// Zero-based condition index.
        condition_index: usize,
        /// New operator and typed value.
        operator: ComparisonOperator,
        /// New typed value.
        value: ConditionValue,
    },
}

/// A property edit could not be applied to the current controller snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ControllerPropertyEditError {
    /// The selected state no longer exists.
    StateNotFound,
    /// The selected transition no longer exists.
    TransitionNotFound,
    /// A transition condition index is invalid or does not name a component condition.
    ConditionNotFound,
    /// A requested priority index is outside the transition list.
    InvalidPriority,
}

impl fmt::Display for ControllerPropertyEditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::StateNotFound => "selected controller state no longer exists",
            Self::TransitionNotFound => "selected controller transition no longer exists",
            Self::ConditionNotFound => "selected transition condition no longer exists",
            Self::InvalidPriority => "transition priority is outside the transition list",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for ControllerPropertyEditError {}

/// Applies one property edit to a clone, leaving the source snapshot untouched.
pub(crate) fn apply_property_edit(
    controller: &AnimationController,
    edit: ControllerPropertyEdit,
) -> Result<AnimationController, ControllerPropertyEditError> {
    let mut edited = controller.clone();
    match edit {
        ControllerPropertyEdit::StateClip { state_id, value } => {
            let state = edited
                .states
                .iter_mut()
                .find(|state| state.id == state_id)
                .ok_or(ControllerPropertyEditError::StateNotFound)?;
            state.clip = value;
        }
        ControllerPropertyEdit::StatePlayback { state_id, value } => {
            let state = edited
                .states
                .iter_mut()
                .find(|state| state.id == state_id)
                .ok_or(ControllerPropertyEditError::StateNotFound)?;
            state.playback = value;
        }
        ControllerPropertyEdit::TransitionSource {
            transition_id,
            value,
        } => {
            let transition = transition_mut(&mut edited, transition_id)?;
            transition.source = value;
        }
        ControllerPropertyEdit::TransitionTarget {
            transition_id,
            value,
        } => {
            let transition = transition_mut(&mut edited, transition_id)?;
            transition.target = value;
        }
        ControllerPropertyEdit::TransitionReentry {
            transition_id,
            value,
        } => {
            let transition = transition_mut(&mut edited, transition_id)?;
            transition.reenter = value;
        }
        ControllerPropertyEdit::TransitionPriority {
            transition_id,
            index,
        } => {
            let Some(current_index) = edited
                .transitions
                .iter()
                .position(|transition| transition.id == transition_id)
            else {
                return Err(ControllerPropertyEditError::TransitionNotFound);
            };
            if index >= edited.transitions.len() {
                return Err(ControllerPropertyEditError::InvalidPriority);
            }
            let transition = edited.transitions.remove(current_index);
            edited.transitions.insert(index, transition);
        }
        ControllerPropertyEdit::TransitionConditions {
            transition_id,
            value,
        } => {
            let transition = transition_mut(&mut edited, transition_id)?;
            transition.conditions = value;
        }
        ControllerPropertyEdit::ConditionOperand {
            transition_id,
            condition_index,
            operator,
            value,
        } => {
            let transition = transition_mut(&mut edited, transition_id)?;
            let Some(TransitionCondition::ComponentField {
                operator: current_operator,
                value: current_value,
                ..
            }) = transition.conditions.get_mut(condition_index)
            else {
                return Err(ControllerPropertyEditError::ConditionNotFound);
            };
            *current_operator = operator;
            *current_value = value;
        }
    }
    Ok(edited)
}

fn transition_mut(
    controller: &mut AnimationController,
    transition_id: AnimationTransitionId,
) -> Result<&mut engine_core::animation::controller::AnimationTransition, ControllerPropertyEditError>
{
    controller
        .transitions
        .iter_mut()
        .find(|transition| transition.id == transition_id)
        .ok_or(ControllerPropertyEditError::TransitionNotFound)
}
