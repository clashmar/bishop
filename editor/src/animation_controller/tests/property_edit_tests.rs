use super::{graph_fixture, reflected_bool_condition};
use crate::animation_controller::document::AnimationControllerDocument;
use crate::animation_controller::property_edit::{
    ControllerPropertyEdit, apply_property_edit,
};
use crate::app::EditorMode;
use crate::commands::animation_controller::EditAnimationControllerCmd;
use crate::commands::editor_command_manager::EditorCommandManager;
use crate::editor_global::with_editor;
use crate::test_utils::setup_editor;
use engine_core::animation::ClipId;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationTransition, AnimationTransitionId,
    ComparisonOperator, ConditionValue, ControllerPlayback, TransitionCondition, TransitionSource,
};
use engine_core::assets::{AssetKey, AssetKind, AssetRegistry};
use engine_core::constants::extensions;
use engine_core::storage::path_utils::resources_folder_current;
use std::fs;
use std::io;
use std::path::PathBuf;

fn register_controller(
    controller_id: AnimationControllerId,
    controller: &AnimationController,
) -> io::Result<PathBuf> {
    let file_name = format!("property-edit-{}.{}", controller_id.0, extensions::ANIMATOR);
    let resource_path = resources_folder_current()
        .join(AssetRegistry::asset_folder(AssetKind::AnimationController))
        .join(&file_name);
    fs::create_dir_all(resource_path.parent().expect("resource path has parent"))?;
    fs::write(
        &resource_path,
        ron::to_string(controller).map_err(io::Error::other)?,
    )?;
    with_editor(|editor| -> io::Result<()> {
        editor.game.asset_registry.register_asset_relative_path(
            AssetKey::AnimationController(controller_id),
            &file_name,
        )?;
        editor.animation_controller_editor.document = Some(AnimationControllerDocument::load(
            controller_id,
            resource_path.clone(),
        )?);
        editor.mode = EditorMode::AnimationController(controller_id);
        Ok(())
    })?;
    Ok(resource_path)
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

#[test]
fn animation_controller_validation_property_edits_undo_redo() -> io::Result<()> {
    let _context = setup_editor("animation_controller_property_edits");
    let controller_id = AnimationControllerId(61);
    let mut initial = graph_fixture();
    initial.transitions.push(AnimationTransition {
        id: AnimationTransitionId(5),
        source: TransitionSource::Any,
        target: initial.entry_state,
        conditions: Vec::new(),
        reenter: false,
    });
    let resource_path = register_controller(controller_id, &initial)?;

    let edits = vec![
        ControllerPropertyEdit::StateClip {
            state_id: initial.states[0].id,
            value: ClipId::Custom("Stand".to_owned()),
        },
        ControllerPropertyEdit::StatePlayback {
            state_id: initial.states[1].id,
            value: ControllerPlayback::Once,
        },
        ControllerPropertyEdit::TransitionSource {
            transition_id: AnimationTransitionId(4),
            value: TransitionSource::State(initial.states[1].id),
        },
        ControllerPropertyEdit::TransitionTarget {
            transition_id: AnimationTransitionId(4),
            value: initial.states[0].id,
        },
        ControllerPropertyEdit::TransitionConditions {
            transition_id: AnimationTransitionId(4),
            value: vec![
                TransitionCondition::ClipFinished,
                reflected_bool_condition(true),
            ],
        },
        ControllerPropertyEdit::ConditionOperand {
            transition_id: AnimationTransitionId(4),
            condition_index: 1,
            operator: ComparisonOperator::NotEq,
            value: ConditionValue::Bool(false),
        },
        ControllerPropertyEdit::TransitionReentry {
            transition_id: AnimationTransitionId(4),
            value: true,
        },
        ControllerPropertyEdit::TransitionPriority {
            transition_id: AnimationTransitionId(5),
            index: 0,
        },
    ];

    let mut manager = EditorCommandManager::new();
    let mut before = initial;
    let mut snapshots = vec![before.clone()];
    for edit in edits {
        let after = apply_property_edit(&before, edit).expect("property edit is valid");
        manager.push(Box::new(EditAnimationControllerCmd::new(
            controller_id,
            before.clone(),
            after.clone(),
        )));
        manager.apply_all();
        assert_eq!(open_controller(), Some(after.clone()));
        let serialized = fs::read_to_string(&resource_path)?;
        assert_eq!(ron::from_str::<AnimationController>(&serialized).map_err(io::Error::other)?, after);
        assert_eq!(manager.undo_stack_len(), snapshots.len());
        snapshots.push(after.clone());
        before = after;
    }

    for expected in snapshots.iter().rev().skip(1) {
        manager.undo();
        assert_eq!(open_controller(), Some(expected.clone()));
        let serialized = fs::read_to_string(&resource_path)?;
        assert_eq!(ron::from_str::<AnimationController>(&serialized).map_err(io::Error::other)?, *expected);
    }
    for expected in snapshots.iter().skip(1) {
        manager.redo();
        assert_eq!(open_controller(), Some(expected.clone()));
        let serialized = fs::read_to_string(&resource_path)?;
        assert_eq!(ron::from_str::<AnimationController>(&serialized).map_err(io::Error::other)?, *expected);
    }

    let final_controller = open_controller().expect("controller remains open");
    assert_eq!(final_controller.transitions[0].id, AnimationTransitionId(5));
    assert_eq!(final_controller.transitions[0].conditions.len(), 0);
    assert_eq!(final_controller.transitions[1].conditions.len(), 2);
    assert!(matches!(
        final_controller.transitions[1].conditions[0],
        TransitionCondition::ClipFinished
    ));
    assert!(matches!(
        final_controller.transitions[1].conditions[1],
        TransitionCondition::ComponentField {
            operator: ComparisonOperator::NotEq,
            value: ConditionValue::Bool(false),
            ..
        }
    ));
    Ok(())
}
