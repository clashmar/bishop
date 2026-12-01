use crate::animation::clips::{ClipDef, ClipState};
use crate::animation::controller::{
    AnimationControllerId, AnimationControllerRuntime, AnimationStateId, ControllerPlayback,
};
use crate::animation::ClipId;
use crate::ecs::Animation;
use std::collections::HashMap;

fn animation_with_controller() -> Animation {
    Animation {
        clips: HashMap::from([
            (ClipId::Idle, ClipDef::default()),
            (ClipId::Run, ClipDef::default()),
        ]),
        current: Some(ClipId::Idle),
        controller: Some(AnimationControllerId(31)),
        ..Default::default()
    }
}

#[test]
fn animation_controller_fields_default_to_unassigned() {
    let animation = Animation::default();

    assert_eq!(animation.controller, None);
    assert_eq!(animation.controller_runtime, None);
    assert!(!animation.controller_override);
    assert_eq!(animation.controller_diagnostic, None);
}

#[test]
fn animation_controller_fields_round_trip_and_runtime_fields_default_on_load(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut animation = animation_with_controller();
    animation.controller_runtime = Some(AnimationControllerRuntime {
        controller_id: AnimationControllerId(31),
        state: AnimationStateId(2),
        playback: ControllerPlayback::Once,
    });
    animation.controller_override = true;

    let serialized = ron::to_string(&animation)?;
    let restored: Animation = ron::from_str(&serialized)?;

    assert_eq!(restored.controller, animation.controller);
    assert_eq!(restored.controller_runtime, None);
    assert!(!restored.controller_override);
    assert_eq!(restored.controller_diagnostic, None);
    Ok(())
}

#[test]
fn set_clip_on_controller_bound_animation_marks_manual_override_before_runtime_initialization() {
    let mut animation = animation_with_controller();

    animation.set_clip(&ClipId::Run);

    assert_eq!(animation.current, Some(ClipId::Run));
    assert!(animation.controller_override);
}

#[test]
fn set_clip_when_clip_is_unchanged_does_not_start_an_override() {
    let mut animation = animation_with_controller();

    animation.set_clip(&ClipId::Idle);

    assert!(!animation.controller_override);
}

#[test]
fn init_runtime_preserves_restored_controller_state() {
    let mut animation = animation_with_controller();
    let runtime = AnimationControllerRuntime {
        controller_id: AnimationControllerId(31),
        state: AnimationStateId(2),
        playback: ControllerPlayback::Once,
    };
    animation.controller_runtime = Some(runtime);
    animation.controller_override = true;

    animation.init_runtime();

    assert_eq!(animation.controller_runtime, Some(runtime));
    assert!(animation.controller_override);
    assert!(animation.states.contains_key(&ClipId::Idle));
    assert!(animation.states.contains_key(&ClipId::Run));
}

#[test]
fn set_clip_on_unbound_animation_keeps_controller_override_disabled() {
    let mut animation = Animation {
        clips: HashMap::from([
            (ClipId::Idle, ClipDef::default()),
            (ClipId::Run, ClipDef::default()),
        ]),
        current: Some(ClipId::Idle),
        ..Default::default()
    };

    animation.set_clip(&ClipId::Run);

    assert_eq!(animation.current, Some(ClipId::Run));
    assert!(!animation.controller_override);
}

#[test]
fn enter_controller_state_restarts_clip_and_stores_runtime_state() {
    let mut animation = animation_with_controller();
    animation.states.insert(
        ClipId::Idle,
        ClipState {
            timer: 0.4,
            col: 2,
            row: 0,
            finished: true,
        },
    );
    animation.controller_override = true;
    let runtime = AnimationControllerRuntime {
        controller_id: AnimationControllerId(31),
        state: AnimationStateId(2),
        playback: ControllerPlayback::Once,
    };

    let expected_state = runtime.state;
    let expected_playback = runtime.playback;
    let expected_controller = runtime.controller_id;
    let entered = animation.enter_controller_state(&ClipId::Idle, runtime);

    assert!(entered);
    assert_eq!(animation.current, Some(ClipId::Idle));
    assert!(animation.states.get(&ClipId::Idle).is_some_and(|state| {
        state.timer == 0.0 && state.col == 0 && state.row == 0 && !state.finished
    }));
    assert!(animation.controller_runtime.as_ref().is_some_and(|runtime| {
        runtime.controller_id == expected_controller
            && runtime.state == expected_state
            && runtime.playback == expected_playback
    }));
    assert!(!animation.controller_override);
}

#[test]
fn resume_controller_clip_preserves_paused_clip_progress() {
    let mut animation = animation_with_controller();
    let paused_state = ClipState {
        timer: 0.25,
        col: 1,
        row: 0,
        finished: false,
    };
    animation.states.insert(ClipId::Idle, paused_state.clone());
    animation.controller_runtime = Some(AnimationControllerRuntime {
        controller_id: AnimationControllerId(31),
        state: AnimationStateId(1),
        playback: ControllerPlayback::Loop,
    });
    animation.current = Some(ClipId::Run);
    animation.controller_override = true;

    let resumed = animation.resume_controller_clip(&ClipId::Idle);

    assert!(resumed);
    assert_eq!(animation.current, Some(ClipId::Idle));
    assert!(animation.states.get(&ClipId::Idle).is_some_and(|state| {
        state.timer == paused_state.timer
            && state.col == paused_state.col
            && state.row == paused_state.row
            && state.finished == paused_state.finished
    }));
    assert!(!animation.controller_override);
}
