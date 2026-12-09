mod document_tests;
mod graph_geometry_tests;
mod interaction_tests;
mod selection_tests;
mod shared_chrome_tests;

use engine_core::animation::controller::{
    AnimationController, AnimationState, AnimationStateId, AnimationTransition,
    AnimationTransitionId, ControllerNodePosition, ControllerPlayback, TransitionSource,
};
use engine_core::animation::ClipId;

pub(super) fn graph_fixture() -> AnimationController {
    AnimationController {
        entry_state: AnimationStateId(0),
        any_state_position: ControllerNodePosition { x: -320.0, y: 0.0 },
        states: vec![
            AnimationState {
                id: AnimationStateId(0),
                name: "Idle".to_string(),
                clip: ClipId::Idle,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 0.0, y: 0.0 },
            },
            AnimationState {
                id: AnimationStateId(1),
                name: "Run".to_string(),
                clip: ClipId::Idle,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 320.0, y: 0.0 },
            },
        ],
        transitions: vec![AnimationTransition {
            id: AnimationTransitionId(4),
            source: TransitionSource::State(AnimationStateId(0)),
            target: AnimationStateId(1),
            conditions: Vec::new(),
            reenter: false,
        }],
    }
}
