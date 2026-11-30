use super::*;
use crate::assets::{AssetKey, AssetKind, AssetRegistry};
use crate::constants::{extensions, paths};
use std::path::PathBuf;

#[test]
fn animation_controller_round_trips_through_ron() -> Result<(), Box<dyn std::error::Error>> {
    let controller = AnimationController {
        entry_state: AnimationStateId(1),
        states: vec![
            AnimationState {
                id: AnimationStateId(1),
                name: "Idle".to_owned(),
                clip_slot: AnimationClipSlotId("locomotion/idle".to_owned()),
                playback: ControllerPlayback::Loop,
            },
            AnimationState {
                id: AnimationStateId(2),
                name: "Stand".to_owned(),
                clip_slot: AnimationClipSlotId("locomotion/stand".to_owned()),
                playback: ControllerPlayback::Once,
            },
        ],
        transitions: vec![AnimationTransition {
            source: TransitionSource::State(AnimationStateId(2)),
            target: AnimationStateId(1),
            conditions: vec![TransitionCondition::ClipFinished],
            reenter: false,
        }],
    };

    let serialized = ron::to_string(&controller)?;
    let decoded: AnimationController = ron::from_str(&serialized)?;
    assert_eq!(ron::to_string(&decoded)?, serialized);
    Ok(())
}

#[test]
fn animation_state_rename_preserves_numeric_transition_ids() {
    let mut controller = AnimationController {
        entry_state: AnimationStateId(1),
        states: vec![
            AnimationState {
                id: AnimationStateId(1),
                name: "Idle".to_owned(),
                clip_slot: AnimationClipSlotId("locomotion/idle".to_owned()),
                playback: ControllerPlayback::Loop,
            },
            AnimationState {
                id: AnimationStateId(2),
                name: "Stand".to_owned(),
                clip_slot: AnimationClipSlotId("locomotion/stand".to_owned()),
                playback: ControllerPlayback::Once,
            },
        ],
        transitions: vec![AnimationTransition {
            source: TransitionSource::State(AnimationStateId(2)),
            target: AnimationStateId(1),
            conditions: vec![TransitionCondition::ClipFinished],
            reenter: false,
        }],
    };

    controller.states[1].name = "Stand Transition".to_owned();

    assert_eq!(controller.states[1].id, AnimationStateId(2));
    assert_eq!(
        controller.transitions[0].source,
        TransitionSource::State(AnimationStateId(2))
    );
    assert_eq!(controller.transitions[0].target, AnimationStateId(1));
}

#[test]
fn animation_controller_asset_kind_registers_canonical_typed_paths(
) -> Result<(), Box<dyn std::error::Error>> {
    let controller_id = AnimationControllerId(12);
    let file_name = PathBuf::from(format!("hero.{}", extensions::ANIMATOR));
    let relative_path = PathBuf::from("characters").join(file_name);
    let canonical_path = PathBuf::from(paths::ANIMATION_CONTROLLERS_FOLDER).join(&relative_path);
    let mut registry = AssetRegistry::default();

    assert_eq!(
        AssetKind::from_path(&relative_path),
        Some(AssetKind::AnimationController)
    );
    assert!(AssetKind::ALL.contains(&AssetKind::AnimationController));
    assert_eq!(
        AssetRegistry::asset_folder(AssetKind::AnimationController),
        PathBuf::from(paths::ANIMATION_CONTROLLERS_FOLDER)
    );
    assert_eq!(
        AssetRegistry::kind_for_key(AssetKey::AnimationController(controller_id)),
        AssetKind::AnimationController
    );
    assert_eq!(
        AssetRegistry::kind_for_resource_path(
            PathBuf::from(paths::RESOURCES_FOLDER).join(&canonical_path),
            paths::RESOURCES_FOLDER,
        ),
        Some(AssetKind::AnimationController)
    );

    registry.register_asset_relative_path(controller_id, &relative_path)?;

    assert_eq!(
        registry.record(AssetKey::AnimationController(controller_id)),
        Some(&crate::assets::AssetRecord::new(canonical_path))
    );
    assert_eq!(
        registry.key_for_path(PathBuf::from(paths::ANIMATION_CONTROLLERS_FOLDER).join(relative_path)),
        Some(AssetKey::AnimationController(controller_id))
    );
    Ok(())
}
