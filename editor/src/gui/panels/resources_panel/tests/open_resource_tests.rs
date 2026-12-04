use super::super::context_menu::{open_resource, ResourceOpenResult};
use crate::app::EditorMode;
use crate::storage::game_io::create_new_game;
use crate::test_utils::{game_fs_test_lock, make_prefab_session_editor, TestGameFolder};
use engine_core::animation::ClipId;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationState, AnimationStateId,
    ControllerNodePosition, ControllerPlayback,
};
use engine_core::assets::{AssetKey, AssetKind, AssetRegistry};
use engine_core::constants::{extensions, paths};
use engine_core::engine_global::set_game_name;
use engine_core::storage::path_utils::resources_folder_current;
use std::io;

#[test]
fn open_resource_registered_prefab_returns_transition() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("open_resource_registered_prefab");
    let (mut editor, room_id, prefab_id, _root) = make_prefab_session_editor(&test_game);

    editor.prefab_editor = None;
    editor.mode = EditorMode::Room(room_id);

    let prefab_path = editor
        .game
        .asset_registry
        .record(AssetKey::Prefab(prefab_id))
        .map(|r| resources_folder_current().join(&r.path))
        .expect("prefab should be registered");

    let result = open_resource(&prefab_path, &mut editor);

    assert_eq!(result, ResourceOpenResult::PrefabTransition(prefab_id));
}

#[test]
fn open_resource_already_open_prefab_returns_transition() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("open_resource_already_open");
    let (mut editor, _room_id, prefab_id, _root) = make_prefab_session_editor(&test_game);

    let prefab_path = editor
        .game
        .asset_registry
        .record(AssetKey::Prefab(prefab_id))
        .map(|r| resources_folder_current().join(&r.path))
        .expect("prefab should be registered");

    editor.toast = None;

    let result = open_resource(&prefab_path, &mut editor);

    assert_eq!(result, ResourceOpenResult::PrefabTransition(prefab_id));
    assert!(editor.toast.is_none());
}

#[test]
fn open_resource_unregistered_prefab_shows_toast() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("open_resource_unregistered_prefab");
    set_game_name(test_game.name());
    let mut editor = crate::app::Editor {
        game: create_new_game(test_game.name().to_string()),
        ..Default::default()
    };

    let unregistered_path = resources_folder_current()
        .join(paths::PREFABS_FOLDER)
        .join(format!("ghost.{}", extensions::PREFAB));
    std::fs::create_dir_all(unregistered_path.parent().unwrap()).unwrap();
    std::fs::write(&unregistered_path, "").unwrap();

    let result = open_resource(&unregistered_path, &mut editor);

    assert_eq!(result, ResourceOpenResult::Handled);
    assert!(
        editor
            .toast
            .as_ref()
            .is_some_and(|t| t.msg == "Unregistered prefab file"),
        "expected toast for unregistered prefab, got: {}",
        editor
            .toast
            .as_ref()
            .map_or("None".to_string(), |t| t.msg.clone())
    );
}

#[test]
fn animation_controller_workspace_resource_open_returns_registered_controller_transition() -> io::Result<()> {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("animation_controller_workspace_resource_open");
    set_game_name(test_game.name());
    let mut editor = crate::app::Editor {
        game: create_new_game(test_game.name().to_string()),
        ..Default::default()
    };
    let controller_id = AnimationControllerId(41);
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
    let file_name = format!("registered.{}", extensions::ANIMATOR);
    editor
        .game
        .asset_registry
        .register_asset_relative_path(controller_id, &file_name)?;
    let controller_path = resources_folder_current()
        .join(AssetRegistry::asset_folder(AssetKind::AnimationController))
        .join(file_name);
    let parent = controller_path
        .parent()
        .ok_or_else(|| io::Error::other("controller path has no parent directory"))?;
    std::fs::create_dir_all(parent)?;
    let contents = ron::to_string(&controller).map_err(io::Error::other)?;
    std::fs::write(&controller_path, contents)?;

    let result = open_resource(&controller_path, &mut editor);
    let opened_id = match result {
        ResourceOpenResult::AnimationControllerTransition(opened_id) => opened_id,
        _ => return Err(io::Error::other("registered controller should open in the editor")),
    };
    assert_eq!(opened_id, controller_id);
    editor.open_animation_controller(opened_id)?;
    assert_eq!(editor.mode, EditorMode::AnimationController(controller_id));
    Ok(())
}

#[test]
fn animation_controller_workspace_resource_open_reports_unregistered_controller() -> io::Result<()> {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("animation_controller_workspace_unregistered");
    set_game_name(test_game.name());
    let mut editor = crate::app::Editor {
        game: create_new_game(test_game.name().to_string()),
        ..Default::default()
    };
    let unregistered_path = resources_folder_current()
        .join(paths::ANIMATION_CONTROLLERS_FOLDER)
        .join(format!("ghost.{}", extensions::ANIMATOR));
    let parent = unregistered_path
        .parent()
        .ok_or_else(|| io::Error::other("controller path has no parent directory"))?;
    std::fs::create_dir_all(parent)?;
    std::fs::write(&unregistered_path, "")?;

    let result = open_resource(&unregistered_path, &mut editor);

    assert_eq!(result, ResourceOpenResult::Handled);
    assert!(editor.toast.as_ref().is_some_and(|toast| {
        toast.msg == "Register this animation controller in Resources before opening it"
    }));
    Ok(())
}
