mod edit_controller_cmd_tests;
mod graph_operations_tests;

use crate::animation_controller::AnimationControllerDocument;
use crate::app::EditorMode;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationState, AnimationStateId,
    ControllerNodePosition, ControllerPlayback,
};
use engine_core::animation::ClipId;
use engine_core::assets::{AssetKey, AssetKind, AssetRegistry};
use engine_core::storage::path_utils::resources_folder_current;
use std::fs;
use std::io;
use std::path::PathBuf;

fn controller_fixture() -> AnimationController {
    AnimationController {
        entry_state: AnimationStateId(0),
        any_state_position: ControllerNodePosition { x: -320.0, y: 0.0 },
        states: vec![AnimationState {
            id: AnimationStateId(0),
            name: "Idle".to_string(),
            clip: ClipId::Idle,
            playback: ControllerPlayback::Loop,
            position: ControllerNodePosition { x: 0.0, y: 0.0 },
        }],
        transitions: Vec::new(),
    }
}

fn second_state() -> AnimationState {
    AnimationState {
        id: AnimationStateId(1),
        name: "Run".to_string(),
        clip: ClipId::Idle,
        playback: ControllerPlayback::Loop,
        position: ControllerNodePosition { x: 300.0, y: 0.0 },
    }
}

fn register_controller(
    controller_id: AnimationControllerId,
    file_name: &str,
    controller: AnimationController,
) -> io::Result<PathBuf> {
    let resource_path = resources_folder_current()
        .join(AssetRegistry::asset_folder(AssetKind::AnimationController))
        .join(file_name);
    if let Some(parent) = resource_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&resource_path, ron::to_string(&controller).map_err(io::Error::other)?)?;

    crate::editor_global::with_editor(|editor| -> io::Result<()> {
        editor.game.asset_registry.register_asset_relative_path(
            AssetKey::AnimationController(controller_id),
            file_name,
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
