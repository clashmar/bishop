use crate::animation_controller::document::AnimationControllerDocument;
use crate::app::{Editor, EditorMode};
use crate::editor_global::with_editor;
use crate::gui::menu_bar::EditorAction;
use crate::test_utils::setup_editor;
use bishop::prelude::{Camera2D, Vec2};
use engine_core::animation::ClipId;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationState, AnimationStateId,
    ControllerNodePosition, ControllerPlayback,
};
use engine_core::assets::{AssetKey, AssetKind, AssetRegistry};
use engine_core::constants::extensions;
use engine_core::prefab::PrefabId;
use engine_core::storage::path_utils::resources_folder_current;
use std::fs;
use std::io;
use std::path::PathBuf;

fn sample_controller(state_name: &str) -> AnimationController {
    AnimationController {
        entry_state: AnimationStateId(1),
        any_state_position: ControllerNodePosition::default(),
        states: vec![AnimationState {
            id: AnimationStateId(1),
            name: state_name.to_owned(),
            clip: ClipId::Idle,
            playback: ControllerPlayback::Loop,
            position: ControllerNodePosition::default(),
        }],
        transitions: Vec::new(),
    }
}

fn register_controller(
    editor: &mut Editor,
    id: AnimationControllerId,
    controller: &AnimationController,
) -> io::Result<PathBuf> {
    let file_name = format!("shared_controller.{}", extensions::ANIMATOR);
    editor
        .game
        .asset_registry
        .register_asset_relative_path(AssetKey::AnimationController(id), &file_name)?;
    let full_path = resources_folder_current()
        .join(AssetRegistry::asset_folder(AssetKind::AnimationController))
        .join(file_name);
    let parent = full_path
        .parent()
        .ok_or_else(|| io::Error::other("controller path has no parent directory"))?;
    fs::create_dir_all(parent)?;
    let contents = ron::to_string(controller).map_err(io::Error::other)?;
    fs::write(&full_path, contents)?;
    Ok(full_path)
}

#[test]
fn animation_controller_workspace_loads_registered_model_from_resource_path() -> io::Result<()> {
    let _context = setup_editor("animation_controller_workspace_load");
    let id = AnimationControllerId(31);
    let expected = sample_controller("Idle State");
    let path = with_editor(|editor| register_controller(editor, id, &expected))?;

    let document = AnimationControllerDocument::load(id, path.clone())?;

    assert_eq!(document.controller_id, id);
    assert_eq!(document.resource_path, path);
    assert_eq!(document.controller, expected);
    Ok(())
}

#[test]
fn animation_controller_workspace_save_and_reopen_preserves_registered_identity() -> io::Result<()> {
    let _context = setup_editor("animation_controller_workspace_reopen");
    let id = AnimationControllerId(32);
    let initial = sample_controller("Idle State");
    let path = with_editor(|editor| register_controller(editor, id, &initial))?;
    let mut document = AnimationControllerDocument::load(id, path.clone())?;
    document.controller.states[0].name = "Edited State".to_owned();

    document.save()?;
    let reopened = AnimationControllerDocument::load(id, path.clone())?;

    assert_eq!(reopened.controller_id, id);
    assert_eq!(reopened.resource_path, path);
    assert_eq!(reopened.controller.states[0].name, "Edited State");
    Ok(())
}

#[test]
fn animation_controller_workspace_entry_preserves_return_mode_and_prefab_navigation() -> io::Result<()> {
    let _context = setup_editor("animation_controller_workspace_entry");
    let controller_id = AnimationControllerId(33);
    let controller = sample_controller("Idle State");
    let previous_mode = EditorMode::Prefab(PrefabId(7));
    let previous_prefab_return = Some(EditorMode::Menu);

    with_editor(|editor| -> io::Result<()> {
        register_controller(editor, controller_id, &controller)?;
        editor.mode = previous_mode;
        editor.return_mode = previous_prefab_return;
        editor.open_animation_controller(controller_id)?;

        assert_eq!(editor.mode, EditorMode::AnimationController(controller_id));
        assert_eq!(editor.animation_controller_editor.return_mode, Some(previous_mode));
        assert_eq!(editor.return_mode, previous_prefab_return);
        Ok(())
    })?;
    Ok(())
}

#[test]
fn animation_controller_workspace_back_restores_the_previous_mode() -> io::Result<()> {
    let _context = setup_editor("animation_controller_workspace_back");
    let controller_id = AnimationControllerId(34);
    let controller = sample_controller("Idle State");
    let previous_mode = EditorMode::Prefab(PrefabId(8));
    let previous_camera = Camera2D::new(Vec2::new(12.0, 24.0), Vec2::new(2.0, 2.0));

    with_editor(|editor| -> io::Result<()> {
        register_controller(editor, controller_id, &controller)?;
        editor.camera = previous_camera.clone();
        editor.mode = previous_mode;
        editor.open_animation_controller(controller_id)?;
        editor.camera.target = Vec2::new(-100.0, -100.0);
        editor.camera.zoom = Vec2::new(0.5, 0.5);

        editor.exit_animation_controller_mode();

        assert_eq!(editor.mode, previous_mode);
        assert_eq!(editor.camera.target, previous_camera.target);
        assert_eq!(editor.camera.zoom, previous_camera.zoom);
        assert!(editor.animation_controller_editor.document.is_none());
        Ok(())
    })?;
    Ok(())
}

#[test]
fn animation_controller_workspace_save_action_persists_current_document_ron() -> io::Result<()> {
    let _context = setup_editor("animation_controller_workspace_save");
    let controller_id = AnimationControllerId(35);
    let initial = sample_controller("Idle State");
    let path = with_editor(|editor| register_controller(editor, controller_id, &initial))?;

    with_editor(|editor| -> io::Result<()> {
        editor.open_animation_controller(controller_id)?;
        let Some(document) = editor.animation_controller_editor.document.as_mut() else {
            return Err(io::Error::other("controller document should be open"));
        };
        document.controller.states[0].name = "Saved State".to_owned();
        assert!(EditorAction::Save.is_available_in(editor.mode));

        editor.save();
        Ok(())
    })?;

    let contents = fs::read_to_string(&path)?;
    let saved: AnimationController = ron::from_str(&contents).map_err(io::Error::other)?;
    assert_eq!(saved.states[0].name, "Saved State");
    Ok(())
}
