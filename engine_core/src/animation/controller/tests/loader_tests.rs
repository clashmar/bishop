use super::super::*;
use crate::animation::clips::ClipDef;
use crate::animation::ClipId;
use crate::assets::AssetRegistry;
use crate::constants::{extensions, paths};
use crate::storage::{ResourceEntry, ResourceKey, ResourceManifest, ResourceSource};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn controller_fixture() -> AnimationController {
    AnimationController {
        entry_state: AnimationStateId(1),
        any_state_position: ControllerNodePosition { x: -240.0, y: 0.0 },
        states: vec![
            AnimationState {
                id: AnimationStateId(1),
                name: "Idle".to_owned(),
                clip: ClipId::Idle,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 0.0, y: 0.0 },
            },
            AnimationState {
                id: AnimationStateId(2),
                name: "Stand".to_owned(),
                clip: ClipId::Custom("Stand".to_owned()),
                position: ControllerNodePosition { x: 80.0, y: 0.0 },
                playback: ControllerPlayback::Once,
            },
        ],
        transitions: vec![AnimationTransition {
            id: AnimationTransitionId(1),
            source: TransitionSource::State(AnimationStateId(2)),
            target: AnimationStateId(1),
            conditions: vec![TransitionCondition::ClipFinished],
            reenter: false,
        }],
    }
}

fn source_with_file(path: &Path, bytes: Vec<u8>) -> Result<ResourceSource, Box<dyn std::error::Error>> {
    let key = ResourceKey::from_native(path)?;
    let manifest = ResourceManifest {
        files: vec![ResourceEntry {
            path: key.clone(),
            byte_len: bytes.len(),
        }],
    };
    Ok(ResourceSource::from_prefetched(
        manifest,
        HashMap::from([(key, bytes)]),
    )?)
}

pub(super) fn register_controller(
    id: AnimationControllerId,
    controller: &AnimationController,
) -> Result<(AssetRegistry, PathBuf, ResourceSource), Box<dyn std::error::Error>> {
    let file_name = format!("controller_{}.{}", id.0, extensions::ANIMATOR);
    let relative_path = PathBuf::from(&file_name);
    let resource_path = PathBuf::from(paths::ANIMATION_CONTROLLERS_FOLDER).join(&relative_path);
    let mut registry = AssetRegistry::default();
    registry.register_asset_relative_path(id, &relative_path)?;
    let bytes = ron::to_string(controller)?.into_bytes();
    let source = source_with_file(&resource_path, bytes)?;
    Ok((registry, resource_path, source))
}

fn empty_source() -> Result<ResourceSource, Box<dyn std::error::Error>> {
    Ok(ResourceSource::from_prefetched(
        ResourceManifest { files: Vec::new() },
        HashMap::new(),
    )?)
}

#[test]
fn get_or_load_reads_and_caches_controller_by_registered_id(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(21);
    let definition = controller_fixture();
    let (registry, _, source) = register_controller(id, &definition)?;
    let mut manager = AnimationControllerManager::default();

    let Ok(loaded) = manager.get_or_load(id, &registry, Some(&source)) else {
        return Err("registered controller did not load".into());
    };
    assert_eq!(loaded.definition.entry_state, definition.entry_state);

    let Ok(cached) = manager.get_or_load(id, &registry, None) else {
        return Err("cached controller was not reused".into());
    };
    assert_eq!(cached.definition.entry_state, definition.entry_state);
    Ok(())
}

#[test]
fn invalidate_forces_controller_to_be_loaded_again_from_a_source(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(30);
    let (registry, resource_path, source) = register_controller(id, &controller_fixture())?;
    let mut manager = AnimationControllerManager::default();

    if manager.get_or_load(id, &registry, Some(&source)).is_err() {
        return Err("registered controller did not load".into());
    }
    manager.invalidate(id);
    let Err(diagnostic) = manager.get_or_load(id, &registry, None) else {
        return Err("invalidated controller reused its old result".into());
    };

    assert_eq!(diagnostic.resource_path.as_deref(), Some(resource_path.as_path()));
    Ok(())
}

#[test]
fn clear_forces_all_controllers_to_be_loaded_again_from_a_source(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(32);
    let (registry, _, source) = register_controller(id, &controller_fixture())?;
    let mut manager = AnimationControllerManager::default();

    if manager.get_or_load(id, &registry, Some(&source)).is_err() {
        return Err("registered controller did not load".into());
    }
    manager.clear();
    let Err(diagnostic) = manager.get_or_load(id, &registry, None) else {
        return Err("cleared controller cache unexpectedly remained available".into());
    };

    assert_eq!(diagnostic.controller_id, id);
    Ok(())
}

#[test]
fn get_or_load_when_resource_is_missing_reports_registered_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(22);
    let (registry, resource_path, _) = register_controller(id, &controller_fixture())?;
    let source = empty_source()?;
    let mut manager = AnimationControllerManager::default();

    let Err(diagnostic) = manager.get_or_load(id, &registry, Some(&source)) else {
        return Err("missing controller resource unexpectedly loaded".into());
    };

    assert_eq!(diagnostic.controller_id, id);
    assert_eq!(diagnostic.resource_path.as_deref(), Some(resource_path.as_path()));
    Ok(())
}

#[test]
fn get_or_load_when_ron_is_malformed_reports_registered_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(23);
    let file_name = format!("controller_{}.{}", id.0, extensions::ANIMATOR);
    let relative_path = PathBuf::from(&file_name);
    let resource_path = PathBuf::from(paths::ANIMATION_CONTROLLERS_FOLDER).join(&relative_path);
    let mut registry = AssetRegistry::default();
    registry.register_asset_relative_path(id, &relative_path)?;
    let source = source_with_file(&resource_path, b"not ron".to_vec())?;
    let mut manager = AnimationControllerManager::default();

    let Err(diagnostic) = manager.get_or_load(id, &registry, Some(&source)) else {
        return Err("malformed controller unexpectedly loaded".into());
    };

    assert_eq!(diagnostic.controller_id, id);
    assert_eq!(diagnostic.resource_path.as_deref(), Some(resource_path.as_path()));
    Ok(())
}

#[test]
fn get_or_load_rejects_invalid_controller_structure(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut duplicate_state = controller_fixture();
    duplicate_state.states[1].id = duplicate_state.states[0].id;

    let mut missing_entry = controller_fixture();
    missing_entry.entry_state = AnimationStateId(99);

    let mut invalid_source = controller_fixture();
    invalid_source.transitions[0].source = TransitionSource::State(AnimationStateId(99));

    let mut invalid_target = controller_fixture();
    invalid_target.transitions[0].target = AnimationStateId(99);

    let mut empty_conditions = controller_fixture();
    empty_conditions.transitions[0].conditions.clear();

    let mut invalid_self_transition = controller_fixture();
    invalid_self_transition.transitions[0].target = AnimationStateId(2);

    let mut invalid_loop_completion = controller_fixture();
    invalid_loop_completion.transitions[0].source = TransitionSource::State(AnimationStateId(1));

    let invalid_definitions = [
        (AnimationControllerId(24), duplicate_state),
        (AnimationControllerId(25), missing_entry),
        (AnimationControllerId(26), invalid_source),
        (AnimationControllerId(27), invalid_target),
        (AnimationControllerId(28), empty_conditions),
        (AnimationControllerId(34), invalid_self_transition),
        (AnimationControllerId(35), invalid_loop_completion),
    ];

    for (id, definition) in invalid_definitions {
        let (registry, _, source) = register_controller(id, &definition)?;
        let mut manager = AnimationControllerManager::default();
        assert!(manager.get_or_load(id, &registry, Some(&source)).is_err());
    }

    Ok(())
}

#[test]
fn compiled_controller_rejects_unavailable_clip_ids(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(29);
    let (registry, _, source) = register_controller(id, &controller_fixture())?;
    let mut manager = AnimationControllerManager::default();
    let Ok(compiled) = manager.get_or_load(id, &registry, Some(&source)) else {
        return Err("registered controller did not load".into());
    };
    let clips = HashMap::from([(ClipId::Idle, ClipDef::default())]);

    assert!(compiled.validate_clips(&clips).is_err());
    Ok(())
}
