use engine_core::animation::controller::{
    AnimationController, AnimationState, AnimationStateId, AnimationTransition,
    AnimationTransitionId, ControllerNodePosition, ControllerPlayback,
    TransitionCondition, TransitionSource,
};
use engine_core::animation::ClipId;
use std::collections::HashSet;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GraphEdit {
    AddState {
        position: ControllerNodePosition,
    },
    RenameState {
        state_id: AnimationStateId,
        name: String,
    },
    SetEntryState {
        state_id: AnimationStateId,
    },
    DuplicateState {
        state_id: AnimationStateId,
    },
    DeleteStates {
        state_ids: Vec<AnimationStateId>,
    },
    AddTransition {
        source: TransitionSource,
        target: AnimationStateId,
    },
    DeleteTransition {
        transition_id: AnimationTransitionId,
    },
    DeleteTransitions {
        transition_ids: Vec<AnimationTransitionId>,
    },
    ReorderTransition {
        transition_id: AnimationTransitionId,
        direction: TransitionPriorityDirection,
    },
    MoveNodes {
        positions: Vec<(GraphNodeId, ControllerNodePosition)>,
    },
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum GraphNodeId {
    AnyState,
    State(AnimationStateId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TransitionPriorityDirection {
    Earlier,
    Later,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GraphEditResult {
    pub(crate) controller: AnimationController,
    pub(crate) edit: GraphEdit,
    pub(crate) created_state_id: Option<AnimationStateId>,
    pub(crate) created_transition_id: Option<AnimationTransitionId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GraphEditError {
    EmptyName,
    StateNotFound,
    TransitionNotFound,
    CannotDeleteLastState,
    InvalidPosition,
    DuplicateNode,
    InvalidTransitionSource,
    InvalidTransitionTarget,
    IdExhausted,
    EmptyEdit,
    TransitionAtPriorityBoundary,
}

impl fmt::Display for GraphEditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyName => "state name cannot be empty",
            Self::StateNotFound => "selected controller state no longer exists",
            Self::TransitionNotFound => "selected controller transition no longer exists",
            Self::CannotDeleteLastState => "a controller must keep at least one state",
            Self::InvalidPosition => "graph node position must be finite",
            Self::DuplicateNode => "a graph node was included more than once",
            Self::InvalidTransitionSource => "transition source state does not exist",
            Self::InvalidTransitionTarget => "transition target state does not exist",
            Self::IdExhausted => "controller graph has exhausted stable IDs",
            Self::EmptyEdit => "graph edit contains no operations",
            Self::TransitionAtPriorityBoundary => "transition is already at that priority boundary",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for GraphEditError {}

pub(crate) fn apply_graph_edit(
    controller: &AnimationController,
    edit: GraphEdit,
) -> Result<GraphEditResult, GraphEditError> {
    let mut edited = controller.clone();
    let mut created_state_id = None;
    let mut created_transition_id = None;

    match &edit {
        GraphEdit::AddState { position } => {
            validate_position(*position)?;
            let id = next_state_id(&edited)?;
            let name = unique_state_name("New State", &edited.states);
            edited.states.push(AnimationState {
                id,
                name,
                clip: ClipId::Idle,
                playback: ControllerPlayback::Loop,
                position: *position,
            });
            if edited.states.len() == 1 {
                edited.entry_state = id;
            }
            created_state_id = Some(id);
        }
        GraphEdit::RenameState { state_id, name } => {
            let name = name.trim();
            if name.is_empty() {
                return Err(GraphEditError::EmptyName);
            }
            let state = edited
                .states
                .iter_mut()
                .find(|state| state.id == *state_id)
                .ok_or(GraphEditError::StateNotFound)?;
            state.name = name.to_string();
        }
        GraphEdit::SetEntryState { state_id } => {
            if !edited.states.iter().any(|state| state.id == *state_id) {
                return Err(GraphEditError::StateNotFound);
            }
            edited.entry_state = *state_id;
        }
        GraphEdit::DuplicateState { state_id } => {
            let mut duplicate = edited
                .states
                .iter()
                .find(|state| state.id == *state_id)
                .cloned()
                .ok_or(GraphEditError::StateNotFound)?;
            let id = next_state_id(&edited)?;
            duplicate.id = id;
            duplicate.name = unique_state_name(&format!("{} Copy", duplicate.name), &edited.states);
            duplicate.position.x += 64.0;
            validate_position(duplicate.position)?;
            edited.states.push(duplicate);
            created_state_id = Some(id);
        }
        GraphEdit::DeleteStates { state_ids } => {
            let selected = state_ids.iter().copied().collect::<HashSet<_>>();
            if selected.is_empty() {
                return Err(GraphEditError::EmptyEdit);
            }
            if selected
                .iter()
                .any(|state_id| !edited.states.iter().any(|state| state.id == *state_id))
            {
                return Err(GraphEditError::StateNotFound);
            }
            edited.states.retain(|state| !selected.contains(&state.id));
            if edited.states.is_empty() {
                return Err(GraphEditError::CannotDeleteLastState);
            }
            edited.transitions.retain(|transition| {
                !selected.contains(&transition.target)
                    && !matches!(transition.source, TransitionSource::State(id) if selected.contains(&id))
            });
            if selected.contains(&edited.entry_state) {
                edited.entry_state = edited.states[0].id;
            }
        }
        GraphEdit::AddTransition { source, target } => {
            if !edited.states.iter().any(|state| state.id == *target) {
                return Err(GraphEditError::InvalidTransitionTarget);
            }
            if let TransitionSource::State(state_id) = *source {
                if !edited.states.iter().any(|state| state.id == state_id) {
                    return Err(GraphEditError::InvalidTransitionSource);
                }
            }
            let id = next_transition_id(&edited)?;
            edited.transitions.push(AnimationTransition {
                id,
                source: *source,
                target: *target,
                conditions: Vec::<TransitionCondition>::new(),
                reenter: false,
            });
            created_transition_id = Some(id);
        }
        GraphEdit::DeleteTransition { transition_id } => {
            delete_transitions(&mut edited, &[*transition_id])?;
        }
        GraphEdit::DeleteTransitions { transition_ids } => {
            if transition_ids.is_empty() {
                return Err(GraphEditError::EmptyEdit);
            }
            delete_transitions(&mut edited, transition_ids)?;
        }
        GraphEdit::ReorderTransition {
            transition_id,
            direction,
        } => {
            let index = edited
                .transitions
                .iter()
                .position(|transition| transition.id == *transition_id)
                .ok_or(GraphEditError::TransitionNotFound)?;
            let destination = match *direction {
                TransitionPriorityDirection::Earlier => index.checked_sub(1),
                TransitionPriorityDirection::Later => {
                    (index + 1 < edited.transitions.len()).then_some(index + 1)
                }
            }
            .ok_or(GraphEditError::TransitionAtPriorityBoundary)?;
            edited.transitions.swap(index, destination);
        }
        GraphEdit::MoveNodes { positions } => {
            if positions.is_empty() {
                return Err(GraphEditError::EmptyEdit);
            }
            let mut seen = HashSet::new();
            for (node, position) in positions {
                validate_position(*position)?;
                if !seen.insert(*node) {
                    return Err(GraphEditError::DuplicateNode);
                }
                if let GraphNodeId::State(state_id) = node {
                    if !edited.states.iter().any(|state| state.id == *state_id) {
                        return Err(GraphEditError::StateNotFound);
                    }
                }
            }
            for (node, position) in positions {
                match node {
                    GraphNodeId::AnyState => edited.any_state_position = *position,
                    GraphNodeId::State(state_id) => {
                        if let Some(state) = edited
                            .states
                            .iter_mut()
                            .find(|state| state.id == *state_id)
                        {
                            state.position = *position;
                        }
                    }
                }
            }
        }
    }
    Ok(GraphEditResult {
        controller: edited,
        edit,
        created_state_id,
        created_transition_id,
    })
}

fn delete_transitions(
    controller: &mut AnimationController,
    transition_ids: &[AnimationTransitionId],
) -> Result<(), GraphEditError> {
    let selected = transition_ids.iter().copied().collect::<HashSet<_>>();
    if selected
        .iter()
        .any(|id| !controller.transitions.iter().any(|transition| transition.id == *id))
    {
        return Err(GraphEditError::TransitionNotFound);
    }
    controller
        .transitions
        .retain(|transition| !selected.contains(&transition.id));
    Ok(())
}

fn next_state_id(controller: &AnimationController) -> Result<AnimationStateId, GraphEditError> {
    match controller.states.iter().map(|state| state.id.0).max() {
        Some(id) => id
            .checked_add(1)
            .map(AnimationStateId)
            .ok_or(GraphEditError::IdExhausted),
        None => Ok(AnimationStateId(0)),
    }
}

fn next_transition_id(
    controller: &AnimationController,
) -> Result<AnimationTransitionId, GraphEditError> {
    match controller
        .transitions
        .iter()
        .map(|transition| transition.id.0)
        .max()
    {
        Some(id) => id
            .checked_add(1)
            .map(AnimationTransitionId)
            .ok_or(GraphEditError::IdExhausted),
        None => Ok(AnimationTransitionId(0)),
    }
}

fn unique_state_name(base: &str, states: &[AnimationState]) -> String {
    if states.iter().all(|state| state.name != base) {
        return base.to_string();
    }
    let mut suffix = 2;
    loop {
        let candidate = format!("{base} {suffix}");
        if states.iter().all(|state| state.name != candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn validate_position(position: ControllerNodePosition) -> Result<(), GraphEditError> {
    if position.x.is_finite() && position.y.is_finite() {
        Ok(())
    } else {
        Err(GraphEditError::InvalidPosition)
    }
}
