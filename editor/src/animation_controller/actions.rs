use bishop::prelude::KeyCode;
use engine_core::animation::controller::{
    AnimationStateId, AnimationTransitionId, ControllerNodePosition,
};

use crate::commands::animation_controller::graph_operations::{
    GraphEdit, TransitionPriorityDirection,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GraphShortcut {
    AddState,
    Duplicate,
    Delete,
    Connect,
    ClearSelection,
}

pub(crate) fn shortcut_for(key: KeyCode, control: bool) -> Option<GraphShortcut> {
    match (key, control) {
        (KeyCode::N, false) => Some(GraphShortcut::AddState),
        (KeyCode::D, true) => Some(GraphShortcut::Duplicate),
        (KeyCode::Delete | KeyCode::Backspace, false) => Some(GraphShortcut::Delete),
        (KeyCode::C, false) => Some(GraphShortcut::Connect),
        (KeyCode::Escape, false) => Some(GraphShortcut::ClearSelection),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GraphMenuAction {
    AddState,
    SetEntry,
    DuplicateState,
    DeleteState,
    DeleteTransition,
    Earlier,
    Later,
}

#[derive(Clone, Copy)]
pub(crate) enum GraphMenuTarget {
    Background(ControllerNodePosition),
    State(AnimationStateId),
    Transition(AnimationTransitionId),
}

pub(crate) fn context_action(
    target: GraphMenuTarget,
    action: GraphMenuAction,
) -> Option<GraphEdit> {
    match (target, action) {
        (GraphMenuTarget::Background(position), GraphMenuAction::AddState) => {
            Some(GraphEdit::AddState { position })
        }
        (GraphMenuTarget::State(state_id), GraphMenuAction::SetEntry) => {
            Some(GraphEdit::SetEntryState { state_id })
        }
        (GraphMenuTarget::State(state_id), GraphMenuAction::DuplicateState) => {
            Some(GraphEdit::DuplicateState { state_id })
        }
        (GraphMenuTarget::State(state_id), GraphMenuAction::DeleteState) => {
            Some(GraphEdit::DeleteStates {
                state_ids: vec![state_id],
            })
        }
        (GraphMenuTarget::Transition(transition_id), GraphMenuAction::DeleteTransition) => {
            Some(GraphEdit::DeleteTransition { transition_id })
        }
        (GraphMenuTarget::Transition(transition_id), GraphMenuAction::Earlier) => {
            Some(GraphEdit::ReorderTransition {
                transition_id,
                direction: TransitionPriorityDirection::Earlier,
            })
        }
        (GraphMenuTarget::Transition(transition_id), GraphMenuAction::Later) => {
            Some(GraphEdit::ReorderTransition {
                transition_id,
                direction: TransitionPriorityDirection::Later,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_controller_edit_command_shortcut_mapping_is_explicit() {
        assert_eq!(shortcut_for(KeyCode::N, false), Some(GraphShortcut::AddState));
        assert_eq!(shortcut_for(KeyCode::D, true), Some(GraphShortcut::Duplicate));
        assert_eq!(shortcut_for(KeyCode::D, false), None);
        assert_eq!(shortcut_for(KeyCode::Delete, false), Some(GraphShortcut::Delete));
        assert_eq!(shortcut_for(KeyCode::C, false), Some(GraphShortcut::Connect));
        assert_eq!(
            shortcut_for(KeyCode::Escape, false),
            Some(GraphShortcut::ClearSelection)
        );
    }

    #[test]
    fn animation_controller_edit_command_context_menu_action_mapping_is_typed() {
        let id = AnimationStateId(4);
        assert_eq!(
            context_action(GraphMenuTarget::State(id), GraphMenuAction::SetEntry),
            Some(GraphEdit::SetEntryState { state_id: id })
        );
        let position = ControllerNodePosition { x: 2.0, y: 3.0 };
        assert_eq!(
            context_action(
                GraphMenuTarget::Background(position),
                GraphMenuAction::AddState,
            ),
            Some(GraphEdit::AddState { position })
        );
    }
}
