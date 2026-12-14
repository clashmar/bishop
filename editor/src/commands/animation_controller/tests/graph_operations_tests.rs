use super::controller_fixture;
use crate::commands::animation_controller::graph_operations::{
    apply_graph_edit, GraphEdit, GraphEditError, GraphNodeId, TransitionPriorityDirection,
};
use engine_core::animation::controller::{
    AnimationStateId, AnimationTransition, AnimationTransitionId, ControllerNodePosition,
    TransitionSource,
};

#[test]
fn animation_controller_edit_command_adds_and_duplicates_states_with_stable_ids() {
    let before = controller_fixture();
    let created = apply_graph_edit(
        &before,
        GraphEdit::AddState {
            position: ControllerNodePosition { x: 300.0, y: 0.0 },
        },
    )
    .expect("adding a state should succeed");
    let created_id = created.created_state_id.expect("new state has an ID");
    assert_eq!(created_id, AnimationStateId(1));

    let duplicated = apply_graph_edit(
        &created.controller,
        GraphEdit::DuplicateState { state_id: created_id },
    )
    .expect("duplicating a state should succeed");
    assert_eq!(
        duplicated.created_state_id,
        Some(AnimationStateId(2))
    );
    assert_eq!(duplicated.controller.states[2].position.x, 364.0);
}

#[test]
fn animation_controller_edit_command_deletes_references_and_preserves_entry_state() {
    let mut before = controller_fixture();
    before.states.push(super::second_state());
    before.entry_state = AnimationStateId(1);
    before.transitions.push(AnimationTransition {
        id: AnimationTransitionId(10),
        source: TransitionSource::State(AnimationStateId(0)),
        target: AnimationStateId(1),
        conditions: Vec::new(),
        reenter: false,
    });
    let after = apply_graph_edit(
        &before,
        GraphEdit::DeleteStates {
            state_ids: vec![AnimationStateId(1)],
        },
    )
    .expect("deleting a referenced state should remove its transitions atomically");

    assert_eq!(after.controller.entry_state, AnimationStateId(0));
    assert!(after.controller.states.iter().all(|state| state.id != AnimationStateId(1)));
    assert!(after.controller.transitions.is_empty());
}

#[test]
fn animation_controller_edit_command_rejects_deleting_the_last_state() {
    let before = controller_fixture();

    assert_eq!(
        apply_graph_edit(
            &before,
            GraphEdit::DeleteStates {
                state_ids: vec![AnimationStateId(0)],
            },
        ),
        Err(GraphEditError::CannotDeleteLastState)
    );
}

#[test]
fn animation_controller_edit_command_adds_and_reorders_empty_transitions() {
    let mut before = controller_fixture();
    before.states.push(super::second_state());
    let first = apply_graph_edit(
        &before,
        GraphEdit::AddTransition {
            source: TransitionSource::Any,
            target: AnimationStateId(1),
        },
    )
    .expect("a transition can be created before conditions are authored");
    let first_id = first.created_transition_id.expect("new transition has an ID");
    assert!(first.controller.transitions[0].conditions.is_empty());

    let second = apply_graph_edit(
        &first.controller,
        GraphEdit::AddTransition {
            source: TransitionSource::State(AnimationStateId(0)),
            target: AnimationStateId(1),
        },
    )
    .expect("second transition should be appended");
    let second_id = second
        .created_transition_id
        .expect("second transition has an ID");
    let reordered = apply_graph_edit(
        &second.controller,
        GraphEdit::ReorderTransition {
            transition_id: second_id,
            direction: TransitionPriorityDirection::Earlier,
        },
    )
    .expect("transition priority should reorder");

    assert_eq!(reordered.controller.transitions[0].id, second_id);
    assert_eq!(reordered.controller.transitions[1].id, first_id);
}

#[test]
fn animation_controller_edit_command_moves_multiple_nodes_without_changing_ids() {
    let mut before = controller_fixture();
    before.states.push(super::second_state());
    let after = apply_graph_edit(
        &before,
        GraphEdit::MoveNodes {
            positions: vec![
                (
                    GraphNodeId::AnyState,
                    ControllerNodePosition { x: -400.0, y: 20.0 },
                ),
                (
                    GraphNodeId::State(AnimationStateId(1)),
                    ControllerNodePosition { x: 360.0, y: 40.0 },
                ),
            ],
        },
    )
    .expect("multiple node positions should update as one edit");

    assert_eq!(after.controller.any_state_position.x, -400.0);
    assert_eq!(after.controller.states[1].position.y, 40.0);
    assert_eq!(after.controller.states[0].id, AnimationStateId(0));
    assert_eq!(after.controller.states[1].id, AnimationStateId(1));
}
