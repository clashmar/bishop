use crate::app::EditorMode;
use crate::commands::asset::CreateAnimationControllerCmd;
use crate::commands::editor_command_manager::EditorCommand;
use crate::editor_global::{take_pending_toast, with_editor};
use crate::test_utils::setup_editor;
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationControllerRuntime, AnimationState,
    AnimationStateId, ControllerNodePosition, ControllerPlayback,
};
use engine_core::animation::{ClipDef, ClipId};
use engine_core::assets::{AssetKey, AssetKind, AssetRecord, AssetRegistry};
use engine_core::constants::extensions;
use engine_core::ecs::{Animation, Entity};
use engine_core::worlds::RoomId;
use std::fs;
use std::path::PathBuf;

#[test]
fn animation_controller_asset_create_writes_canonical_ron_and_registers_typed_identity(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_asset_create");
    let file_name = format!("hero.{}", extensions::ANIMATOR);
    let full_path = controller_path(&file_name);
    let relative_path = controller_relative_path(&file_name);

    CreateAnimationControllerCmd::new(&file_name)?.execute();

    let controller_key = with_editor(|editor| editor.game.asset_registry.key_for_path(&relative_path));
    let Some(AssetKey::AnimationController(controller_id)) = controller_key else {
        return Err("created controller is not registered with a typed identity".into());
    };
    assert!(full_path.is_file());
    let contents = fs::read_to_string(&full_path)?;
    let controller: AnimationController = ron::from_str(&contents)?;
    assert_eq!(
        controller,
        AnimationController {
            entry_state: AnimationStateId(0),
            any_state_position: ControllerNodePosition { x: -240.0, y: 0.0 },
            states: vec![AnimationState {
                id: AnimationStateId(0),
                name: "Idle".to_owned(),
                clip: ClipId::Idle,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 0.0, y: 0.0 },
            }],
            transitions: Vec::new(),
        }
    );
    assert_eq!(
        with_editor(|editor| editor.game.asset_registry.record(AssetKey::AnimationController(controller_id)).cloned()),
        Some(AssetRecord::new(relative_path))
    );
    Ok(())
}

#[test]
fn animation_controller_asset_collision_preserves_existing_file_and_registry(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_asset_collision");
    let file_name = format!("occupied.{}", extensions::ANIMATOR);
    let full_path = controller_path(&file_name);
    fs::create_dir_all(full_path.parent().expect("controller folder exists"))?;
    fs::write(&full_path, b"pre-existing-controller")?;

    CreateAnimationControllerCmd::new(&file_name)?.execute();

    assert_eq!(fs::read(&full_path)?, b"pre-existing-controller");
    assert!(with_editor(|editor| editor.game.asset_registry.records().is_empty()));
    let Some(toast) = take_pending_toast() else {
        return Err("colliding controller creation did not report a failure".into());
    };
    assert!(toast.msg.contains("already exists"));
    Ok(())
}

#[test]
fn animation_controller_asset_undo_removes_only_its_file_and_redo_reuses_identity(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_asset_undo_redo");
    let file_name = format!("reusable.{}", extensions::ANIMATOR);
    let full_path = controller_path(&file_name);
    let relative_path = controller_relative_path(&file_name);
    let unrelated_path = controller_path("unrelated.txt");
    fs::create_dir_all(full_path.parent().expect("controller folder exists"))?;
    fs::write(&unrelated_path, b"keep")?;
    let mut command = CreateAnimationControllerCmd::new(&file_name)?;

    command.execute();
    let original_key = with_editor(|editor| editor.game.asset_registry.key_for_path(&relative_path));
    assert!(matches!(original_key, Some(AssetKey::AnimationController(_))));

    command.undo();
    assert!(!full_path.exists());
    assert_eq!(fs::read(&unrelated_path)?, b"keep");
    assert!(with_editor(|editor| editor.game.asset_registry.key_for_path(&relative_path)).is_none());

    command.execute();
    assert!(full_path.is_file());
    assert_eq!(with_editor(|editor| editor.game.asset_registry.key_for_path(&relative_path)), original_key);
    Ok(())
}

#[test]
fn animation_controller_asset_rolls_back_created_file_when_registry_insertion_fails(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_asset_registry_rollback");
    let file_name = format!("conflict.{}", extensions::ANIMATOR);
    let full_path = controller_path(&file_name);
    let relative_path = controller_relative_path(&file_name);
    let conflicting_key = AssetKey::AnimationController(AnimationControllerId(77));
    let mut registry = AssetRegistry::default();
    registry.register_asset_relative_path(conflicting_key, PathBuf::from(&file_name))?;
    let registry_without_derived_lookup: AssetRegistry = ron::from_str(&ron::to_string(&registry)?)?;
    assert!(registry_without_derived_lookup.key_for_path(&relative_path).is_none());
    with_editor(|editor| editor.game.asset_registry = registry_without_derived_lookup);

    CreateAnimationControllerCmd::new(&file_name)?.execute();

    assert!(!full_path.exists());
    assert_eq!(
        with_editor(|editor| editor.game.asset_registry.record(conflicting_key).cloned()),
        Some(AssetRecord::new(relative_path))
    );
    let Some(toast) = take_pending_toast() else {
        return Err("registry conflict did not report a failed creation".into());
    };
    assert!(toast.msg.contains("Create animation controller failed"));
    Ok(())
}

#[test]
fn animation_controller_asset_assignment_failure_rolls_back_creation(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_asset_assignment_rollback");
    let file_name = format!("missing-target.{}", extensions::ANIMATOR);
    let relative_path = controller_relative_path(&file_name);
    let full_path = controller_path(&file_name);
    let command = CreateAnimationControllerCmd::new(&file_name)?
        .with_assignment(Entity(702), EditorMode::Room(RoomId(1)), Animation::default())?;
    let mut command = command;

    command.execute();

    assert!(!full_path.exists());
    assert!(with_editor(|editor| editor.game.asset_registry.key_for_path(&relative_path)).is_none());
    assert!(with_editor(|editor| editor.game.ecs.get::<Animation>(Entity(702)).is_none()));
    let Some(toast) = take_pending_toast() else {
        return Err("failed assignment did not report a failure".into());
    };
    assert!(toast.msg.contains("target Animation component"));
    Ok(())
}

#[test]
fn animation_controller_asset_create_assign_undo_redo_restores_animation_state(
) -> Result<(), Box<dyn std::error::Error>> {
    let _context = setup_editor("animation_controller_asset_assignment");
    let entity = Entity(701);
    let mode = EditorMode::Room(RoomId(1));
    let mut animation = Animation::default();
    let clip_ids = [
        ClipId::Idle,
        ClipId::Walk,
        ClipId::Run,
        ClipId::Jump,
        ClipId::Fall,
        ClipId::Custom("Fidget".to_owned()),
    ];
    for clip_id in &clip_ids {
        animation.clips.insert(clip_id.clone(), ClipDef::default());
    }
    animation.controller = Some(AnimationControllerId(50));
    animation.controller_runtime = Some(AnimationControllerRuntime {
        controller_id: AnimationControllerId(50),
        state: AnimationStateId(0),
        playback: ControllerPlayback::Loop,
    });
    animation.controller_override = true;
    with_editor(|editor| editor.game.ecs.add_component_to_entity(entity, animation.clone()));

    let file_name = format!("assigned.{}", extensions::ANIMATOR);
    let relative_path = controller_relative_path(&file_name);
    let full_path = controller_path(&file_name);
    let mut command = CreateAnimationControllerCmd::new(&file_name)?
        .with_assignment(entity, mode, animation.clone())?;
    command.execute();

    let Some(AssetKey::AnimationController(controller_id)) = with_editor(|editor| {
        editor.game.asset_registry.key_for_path(&relative_path)
    }) else {
        return Err("created controller is not registered".into());
    };
    with_editor(|editor| {
        let assigned = editor.game.ecs.get::<Animation>(entity).expect("animation exists");
        assert_eq!(assigned.controller, Some(controller_id));
        assert_eq!(assigned.controller_runtime, None);
        assert!(!assigned.controller_override);
    });
    let seeded_controller: AnimationController = ron::from_str(&fs::read_to_string(&full_path)?)?;
    let seeded_clips = seeded_controller
        .states
        .iter()
        .map(|state| state.clip.clone())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(seeded_clips, clip_ids.iter().cloned().collect());
    assert_eq!(seeded_controller.states.len(), clip_ids.len());
    assert_eq!(
        seeded_controller
            .states
            .iter()
            .find(|state| state.id == seeded_controller.entry_state)
            .map(|state| &state.clip),
        Some(&ClipId::Idle)
    );

    command.undo();
    assert!(!full_path.exists());
    with_editor(|editor| {
        let restored = editor.game.ecs.get::<Animation>(entity).expect("animation exists");
        assert_eq!(restored.controller, animation.controller);
        assert_eq!(restored.controller_runtime, animation.controller_runtime);
        assert_eq!(restored.controller_override, animation.controller_override);
    });

    command.execute();
    with_editor(|editor| {
        let redone = editor.game.ecs.get::<Animation>(entity).expect("animation exists");
        assert_eq!(redone.controller, Some(controller_id));
        assert_eq!(redone.controller_runtime, None);
        assert!(!redone.controller_override);
    });
    Ok(())
}

fn controller_relative_path(file_name: &str) -> PathBuf {
    AssetRegistry::asset_folder(AssetKind::AnimationController).join(file_name)
}

fn controller_path(file_name: &str) -> PathBuf {
    resources_folder_current().join(controller_relative_path(file_name))
}
