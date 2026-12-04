use super::super::controller_selector::{
    assignment_command, controller_file_name, create_controller_command, queue_controller_open,
};
use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::scene::UpdateComponentCmd;
use crate::editor_global::{apply_pending_editor_actions, with_editor};
use crate::test_utils::setup_editor;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerDiagnostic, AnimationControllerId,
    AnimationControllerRuntime, AnimationState, AnimationStateId, ControllerNodePosition,
    ControllerPlayback,
};
use engine_core::animation::{ClipDef, ClipId};
use engine_core::assets::{AssetKey, AssetKind, AssetRegistry};
use engine_core::constants::extensions;
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::ecs::{Animation, Entity, SpriteId};
use engine_core::worlds::RoomId;
use std::fs;
use std::io;
use std::path::PathBuf;

fn animation_with_runtime() -> Animation {
    let controller_id = AnimationControllerId(41);
    let mut animation = Animation {
        controller: Some(controller_id),
        current: Some(ClipId::Idle),
        controller_runtime: Some(AnimationControllerRuntime {
            controller_id,
            state: AnimationStateId(7),
            playback: ControllerPlayback::Loop,
        }),
        controller_override: true,
        controller_diagnostic: Some(AnimationControllerDiagnostic {
            controller_id,
            resource_path: None,
            message: "stale diagnostic".to_owned(),
        }),
        ..Default::default()
    };
    animation.clips.insert(ClipId::Idle, ClipDef::default());
    animation.sprite_cache.insert(ClipId::Idle, SpriteId(9));
    animation
}

fn execute_assignment(
    animation: &Animation,
    controller_id: Option<AnimationControllerId>,
) -> (UpdateComponentCmd, Entity) {
    let mut command = None;
    let entity = with_editor(|editor| {
        let entity = editor
            .game
            .ecs
            .create_entity()
            .with(animation.clone())
            .finish();
        command = Some(
            assignment_command(
                entity,
                EditorMode::Room(RoomId(1)),
                animation,
                controller_id,
            )
            .expect("Animation assignment command should serialize"),
        );
        entity
    });
    let mut command = command.expect("Animation assignment command should be created");
    command.execute();
    (command, entity)
}

#[test]
fn animation_controller_assignment_select_undo_redo_restores_controller_and_transient_state() {
    let _context = setup_editor("animation_controller_assignment_select");
    let before = animation_with_runtime();
    let selected_controller = AnimationControllerId(82);

    let (mut command, entity) = execute_assignment(&before, Some(selected_controller));
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, Some(selected_controller));
        assert_eq!(animation.controller_runtime, None);
        assert!(!animation.controller_override);
        assert_eq!(animation.controller_diagnostic, None);
        assert_eq!(animation.current, Some(ClipId::Idle));
        assert_eq!(animation.sprite_cache.get(&ClipId::Idle), Some(&SpriteId(9)));
    });

    command.undo();
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, before.controller);
        assert_eq!(animation.controller_runtime, before.controller_runtime);
        assert_eq!(animation.controller_override, before.controller_override);
        assert_eq!(animation.current, before.current);
        assert_eq!(animation.sprite_cache, before.sprite_cache);
    });

    command.execute();
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, Some(selected_controller));
        assert_eq!(animation.controller_runtime, None);
        assert!(!animation.controller_override);
    });
}

#[test]
fn animation_controller_assignment_clear_undo_redo_restores_authored_id_and_runtime() {
    let _context = setup_editor("animation_controller_assignment_clear");
    let before = animation_with_runtime();
    let (mut command, entity) = execute_assignment(&before, None);

    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, None);
        assert_eq!(animation.controller_runtime, None);
        assert!(!animation.controller_override);
    });

    command.undo();
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, before.controller);
        assert_eq!(animation.controller_runtime, before.controller_runtime);
        assert_eq!(animation.controller_override, before.controller_override);
    });

    command.execute();
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, None);
        assert_eq!(animation.controller_runtime, None);
    });
}

#[test]
fn animation_controller_assignment_create_is_one_undoable_create_and_assign_command() {
    let _context = setup_editor("animation_controller_assignment_create");
    let before = animation_with_runtime();
    let (entity, mut command) = with_editor(|editor| {
        let entity = editor
            .game
            .ecs
            .create_entity()
            .with(before.clone())
            .finish();
        let command = create_controller_command(
            format!("Created Controller.{}", extensions::ANIMATOR),
            entity,
            EditorMode::Room(RoomId(1)),
            &before,
        )
        .expect("Create-and-assign command should be created");
        (entity, command)
    });

    command.execute();
    let created_id = with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        let controller_id = animation.controller.expect("controller should be assigned");
        assert!(editor
            .game
            .asset_registry
            .record(AssetKey::AnimationController(controller_id))
            .is_some());
        assert_eq!(animation.controller_runtime, None);
        assert!(!animation.controller_override);
        assert_eq!(animation.controller_diagnostic, None);
        controller_id
    });

    command.undo();
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, before.controller);
        assert_eq!(animation.controller_runtime, before.controller_runtime);
        assert_eq!(animation.controller_override, before.controller_override);
        assert!(editor
            .game
            .asset_registry
            .record(AssetKey::AnimationController(created_id))
            .is_none());
    });

    command.execute();
    with_editor(|editor| {
        let animation = editor
            .game
            .ecs
            .get::<Animation>(entity)
            .expect("Animation should exist");
        assert_eq!(animation.controller, Some(created_id));
        assert!(editor
            .game
            .asset_registry
            .record(AssetKey::AnimationController(created_id))
            .is_some());
    });
}

#[test]
fn animation_controller_assignment_create_validates_names_and_registry_collisions() {
    let _context = setup_editor("animation_controller_assignment_name");
    let mut registry = AssetRegistry::default();
    let existing_name = format!("Existing.{}", extensions::ANIMATOR);
    registry
        .register_asset_relative_path(AnimationControllerId(73), &existing_name)
        .expect("controller path should register");

    assert_eq!(
        controller_file_name(" New Controller ", &registry),
        Ok(PathBuf::from(format!(
            "New Controller.{}",
            extensions::ANIMATOR
        )))
    );
    assert!(controller_file_name("  ", &registry).is_err());
    assert!(controller_file_name("../Nested", &registry).is_err());
    assert!(controller_file_name("Nested\\Controller", &registry).is_err());
    assert!(controller_file_name("Existing", &registry).is_err());
}

#[test]
fn animation_controller_assignment_create_rejects_existing_file_before_queueing() {
    let _context = setup_editor("animation_controller_assignment_file_collision");
    let file_name = format!("Existing.{}", extensions::ANIMATOR);
    let full_path = resources_folder_current()
        .join(AssetRegistry::asset_folder(AssetKind::AnimationController))
        .join(&file_name);
    fs::create_dir_all(
        full_path
            .parent()
            .expect("controller file should have a parent"),
    )
    .expect("controller directory should be created");
    fs::write(&full_path, "existing asset")
        .expect("existing controller file should be written");

    assert!(controller_file_name("Existing", &AssetRegistry::default()).is_err());
}

#[test]
fn animation_controller_workspace_inspector_open_enters_assigned_controller() -> io::Result<()> {
    let _context = setup_editor("animation_controller_workspace_inspector_open");
    let controller_id = AnimationControllerId(99);
    let controller = AnimationController {
        entry_state: AnimationStateId(1),
        any_state_position: ControllerNodePosition::default(),
        states: vec![AnimationState {
            id: AnimationStateId(1),
            name: "Idle".to_owned(),
            clip: ClipId::Idle,
            playback: ControllerPlayback::Loop,
            position: ControllerNodePosition::default(),
        }],
        transitions: Vec::new(),
    };
    let file_name = format!("inspector.{}", extensions::ANIMATOR);

    with_editor(|editor| -> io::Result<()> {
        editor
            .game
            .asset_registry
            .register_asset_relative_path(controller_id, &file_name)?;
        let path = resources_folder_current()
            .join(AssetRegistry::asset_folder(AssetKind::AnimationController))
            .join(&file_name);
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("controller path has no parent directory"))?;
        fs::create_dir_all(parent)?;
        let contents = ron::to_string(&controller).map_err(io::Error::other)?;
        fs::write(&path, contents)?;
        Ok(())
    })?;

    queue_controller_open(controller_id);
    apply_pending_editor_actions();

    with_editor(|editor| {
        assert_eq!(editor.mode, EditorMode::AnimationController(controller_id));
        assert_eq!(
            editor
                .animation_controller_editor
                .document
                .as_ref()
                .map(|document| document.controller_id()),
            Some(controller_id)
        );
    });
    Ok(())
}
