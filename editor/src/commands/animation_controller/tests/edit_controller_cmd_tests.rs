use super::{controller_fixture, register_controller};
use crate::app::EditorMode;
use crate::commands::animation_controller::EditAnimationControllerCmd;
use crate::commands::animation_controller::edit_controller_cmd::atomic_replace;
use crate::commands::editor_command_manager::{EditorCommand, EditorCommandManager};
use crate::editor_global::{take_pending_toast, with_editor};
use crate::test_utils::setup_editor;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationState, AnimationStateId,
    ControllerNodePosition, ControllerPlayback,
};
use engine_core::animation::ClipId;
use engine_core::constants::extensions;
use std::fs;
use std::io;
use std::path::PathBuf;

#[test]
fn animation_controller_edit_command_snapshot_executes_undoes_and_redoes_atomically(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_edit_snapshot");
    let controller_id = AnimationControllerId(31);
    let before = controller_fixture();
    let file_name = format!("snapshot.{}", extensions::ANIMATOR);
    let resource_path = register_controller(controller_id, &file_name, before.clone())?;
    let mut after = before.clone();
    after.states.push(AnimationState {
        id: AnimationStateId(1),
        name: "Run".to_string(),
        clip: ClipId::Idle,
        playback: ControllerPlayback::Loop,
        position: ControllerNodePosition { x: 300.0, y: 0.0 },
    });

    let mut manager = EditorCommandManager::new();
    manager.push(Box::new(EditAnimationControllerCmd::new(
        controller_id,
        before.clone(),
        after.clone(),
    )));
    manager.apply_all();

    if let Some(toast) = take_pending_toast() {
        return Err(toast.msg.into());
    }
    assert_eq!(open_controller(), Some(after.clone()));
    assert_eq!(read_controller(&resource_path)?, after);
    assert_eq!(manager.undo_stack_len(), 1);

    manager.undo();
    assert_eq!(open_controller(), Some(before.clone()));
    assert_eq!(read_controller(&resource_path)?, before);
    assert_eq!(manager.redo_stack_len(), 1);

    manager.redo();
    assert_eq!(open_controller(), Some(after.clone()));
    assert_eq!(read_controller(&resource_path)?, after);
    assert_eq!(manager.undo_stack_len(), 1);
    Ok(())
}

#[test]
fn animation_controller_edit_command_failed_write_preserves_document_and_resource(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_edit_write_failure");
    let controller_id = AnimationControllerId(32);
    let before = controller_fixture();
    let file_name = format!("write-failure.{}", extensions::ANIMATOR);
    let resource_path = register_controller(controller_id, &file_name, before.clone())?;
    let mut after = before.clone();
    after.states[0].name = "Changed".to_string();
    fs::remove_file(&resource_path)?;
    fs::create_dir(&resource_path)?;
    let sentinel_path = resource_path.join("sentinel");
    fs::write(&sentinel_path, b"keep")?;

    let mut command = EditAnimationControllerCmd::new(controller_id, before.clone(), after);
    command.execute();
    command.undo();

    assert_eq!(open_controller(), Some(before));
    assert_eq!(fs::read(&sentinel_path)?, b"keep");
    assert!(atomic_replace(&resource_path, b"replacement").is_err());
    assert_eq!(fs::read(&sentinel_path)?, b"keep");
    assert!(take_pending_toast().is_some());
    Ok(())
}

#[test]
fn animation_controller_edit_command_applies_only_to_its_open_document(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_edit_mode");
    let controller_id = AnimationControllerId(33);
    let before = controller_fixture();
    let file_name = format!("mode.{}", extensions::ANIMATOR);
    register_controller(controller_id, &file_name, before.clone())?;
    let command = EditAnimationControllerCmd::new(controller_id, before.clone(), before);

    assert!(command.applies_in_mode(EditorMode::AnimationController(controller_id)));
    assert!(!command.applies_in_mode(EditorMode::AnimationController(AnimationControllerId(
        controller_id.0 + 1,
    ))));
    Ok(())
}

#[test]
fn animation_controller_edit_command_round_trips_state_mutations_as_snapshots(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::commands::animation_controller::graph_operations::{GraphEdit, apply_graph_edit};

    let initial = controller_fixture();
    let add = apply_graph_edit(
        &initial,
        GraphEdit::AddState {
            position: ControllerNodePosition { x: 300.0, y: 0.0 },
        },
    )?;
    let new_id = add.created_state_id.expect("new state has an ID");
    let rename = apply_graph_edit(
        &add.controller,
        GraphEdit::RenameState {
            state_id: new_id,
            name: "Walk".to_string(),
        },
    )?;
    let duplicate = apply_graph_edit(
        &rename.controller,
        GraphEdit::DuplicateState { state_id: new_id },
    )?;
    let duplicate_id = duplicate.created_state_id.expect("duplicate has an ID");
    let delete = apply_graph_edit(
        &duplicate.controller,
        GraphEdit::DeleteStates {
            state_ids: vec![new_id],
        },
    )?;
    assert!(delete.controller.states.iter().all(|state| state.id != new_id));
    assert!(delete.controller.states.iter().any(|state| state.id == duplicate_id));

    assert_snapshot_history(
        "animation_controller_state_mutations",
        AnimationControllerId(41),
        initial,
        vec![add.controller, rename.controller, duplicate.controller, delete.controller],
    )
}

#[test]
fn animation_controller_edit_command_round_trips_transition_priority_and_deletion(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::commands::animation_controller::graph_operations::{
        GraphEdit, TransitionPriorityDirection, apply_graph_edit,
    };
    use engine_core::animation::controller::TransitionSource;

    let mut initial = controller_fixture();
    initial.states.push(super::second_state());
    let first = apply_graph_edit(
        &initial,
        GraphEdit::AddTransition {
            source: TransitionSource::Any,
            target: AnimationStateId(1),
        },
    )?;
    let first_id = first.created_transition_id.expect("transition has an ID");
    let second = apply_graph_edit(
        &first.controller,
        GraphEdit::AddTransition {
            source: TransitionSource::State(AnimationStateId(0)),
            target: AnimationStateId(1),
        },
    )?;
    let second_id = second.created_transition_id.expect("transition has an ID");
    let reordered = apply_graph_edit(
        &second.controller,
        GraphEdit::ReorderTransition {
            transition_id: second_id,
            direction: TransitionPriorityDirection::Earlier,
        },
    )?;
    let deleted = apply_graph_edit(
        &reordered.controller,
        GraphEdit::DeleteTransition {
            transition_id: first_id,
        },
    )?;

    assert_snapshot_history(
        "animation_controller_transition_mutations",
        AnimationControllerId(42),
        initial,
        vec![first.controller, second.controller, reordered.controller, deleted.controller],
    )
}

#[test]
fn animation_controller_edit_command_round_trips_group_position_as_one_command(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::commands::animation_controller::graph_operations::{
        GraphEdit, GraphNodeId, apply_graph_edit,
    };

    let mut initial = controller_fixture();
    initial.states.push(super::second_state());
    let moved = apply_graph_edit(
        &initial,
        GraphEdit::MoveNodes {
            positions: vec![
                (GraphNodeId::AnyState, ControllerNodePosition { x: -400.0, y: 20.0 }),
                (
                    GraphNodeId::State(AnimationStateId(1)),
                    ControllerNodePosition { x: 360.0, y: 40.0 },
                ),
            ],
        },
    )?;

    assert_snapshot_history(
        "animation_controller_group_move",
        AnimationControllerId(43),
        initial,
        vec![moved.controller],
    )
}

fn assert_snapshot_history(
    label: &str,
    controller_id: AnimationControllerId,
    initial: AnimationController,
    snapshots: Vec<AnimationController>,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::commands::animation_controller::EditAnimationControllerCmd;
    use crate::commands::editor_command_manager::EditorCommandManager;

    let _context = setup_editor(label);
    let file_name = format!("history-{}.{}", controller_id.0, extensions::ANIMATOR);
    let resource_path = register_controller(controller_id, &file_name, initial.clone())?;
    let mut manager = EditorCommandManager::new();
    let mut before = initial;
    let mut expected = vec![before.clone()];

    for after in snapshots {
        manager.push(Box::new(EditAnimationControllerCmd::new(
            controller_id,
            before.clone(),
            after.clone(),
        )));
        manager.apply_all();
        assert_eq!(open_controller(), Some(after.clone()));
        assert_eq!(read_controller(&resource_path)?, after);
        before = open_controller().expect("document remains open");
        expected.push(before.clone());
    }

    assert_eq!(manager.undo_stack_len(), expected.len() - 1);
    for snapshot in expected.iter().rev().skip(1) {
        manager.undo();
        assert_eq!(open_controller(), Some(snapshot.clone()));
        assert_eq!(read_controller(&resource_path)?, *snapshot);
    }
    for snapshot in expected.iter().skip(1) {
        manager.redo();
        assert_eq!(open_controller(), Some(snapshot.clone()));
        assert_eq!(read_controller(&resource_path)?, *snapshot);
    }
    Ok(())
}

fn open_controller() -> Option<AnimationController> {
    with_editor(|editor| {
        editor
            .animation_controller_editor
            .document
            .as_ref()
            .map(|document| document.controller().clone())
    })
}

fn read_controller(path: &PathBuf) -> io::Result<AnimationController> {
    let contents = fs::read_to_string(path)?;
    ron::from_str(&contents).map_err(io::Error::other)
}
