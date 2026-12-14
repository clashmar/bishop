use super::evaluator_fixtures::*;
use super::*;
use crate::animation::clips::ClipState;
use crate::animation::ClipId;

#[test]
fn empty_transition_conditions_make_an_unconditional_transition() -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(829);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.transitions = vec![state_transition(
        AnimationTransitionId(0),
        AnimationStateId(1),
        AnimationStateId(2),
        Vec::new(),
        false,
    )];
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Run));
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(2))
    );
    Ok(())
}

#[test]
fn evaluator_requires_every_condition_on_an_edge_and_uses_first_eligible_edge(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(830);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.transitions = vec![
        state_transition(
            AnimationTransitionId(1),
            AnimationStateId(1),
            AnimationStateId(2),
            vec![
                component_condition("active", ComparisonOperator::Eq, ConditionValue::Bool(true)),
                component_condition("lives", ComparisonOperator::Greater, ConditionValue::I32(10)),
            ],
            false,
        ),
        state_transition(
            AnimationTransitionId(2),
            AnimationStateId(1),
            AnimationStateId(3),
            vec![component_condition(
                "active",
                ComparisonOperator::Eq,
                ConditionValue::Bool(true),
            )],
            false,
        ),
        state_transition(
            AnimationTransitionId(3),
            AnimationStateId(1),
            AnimationStateId(2),
            vec![component_condition(
                "active",
                ComparisonOperator::Eq,
                ConditionValue::Bool(true),
            )],
            false,
        ),
    ];
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Attack));
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(3))
    );
    Ok(())
}

#[test]
fn evaluator_checks_any_state_edges_before_state_local_edges(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(831);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.transitions = vec![
        AnimationTransition {
            id: AnimationTransitionId(1),
            source: TransitionSource::State(AnimationStateId(1)),
            target: AnimationStateId(2),
            conditions: vec![component_condition(
                "active",
                ComparisonOperator::Eq,
                ConditionValue::Bool(true),
            )],
            reenter: false,
        },
        AnimationTransition {
            id: AnimationTransitionId(2),
            source: TransitionSource::Any,
            target: AnimationStateId(3),
            conditions: vec![component_condition(
                "active",
                ComparisonOperator::Eq,
                ConditionValue::Bool(true),
            )],
            reenter: false,
        },
    ];
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Attack));
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(3))
    );
    Ok(())
}

#[test]
fn missing_state_clip_fails_closed_without_changing_the_current_clip(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(851);
    let (ecs, entity) = fixture_entity();
    let definition = base_definition();
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    animation.clips.remove(&ClipId::Attack);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Idle));
    assert!(animation.controller_diagnostic.is_some());
    assert_eq!(animation.controller_runtime, None);
    Ok(())
}

#[test]
fn evaluator_initializes_controller_entry_state() -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(837);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.entry_state = AnimationStateId(2);
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Run));
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(2))
    );
    Ok(())
}

#[test]
fn clip_finished_transition_uses_controller_state_progress(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(833);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.states[0].playback = ControllerPlayback::Once;
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(2),
        vec![TransitionCondition::ClipFinished],
        false,
    ));
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    animation.controller_runtime = Some(AnimationControllerRuntime {
        controller_id: id,
        state: AnimationStateId(1),
        playback: ControllerPlayback::Once,
    });
    animation.states.get_mut(&ClipId::Idle).expect("idle state exists").finished = true;

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Run));
    Ok(())
}

#[test]
fn manual_override_preserves_logical_entry_and_resumes_paused_progress(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(834);
    let (ecs, entity) = fixture_entity();
    let definition = base_definition();
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    let paused = ClipState {
        timer: 0.3,
        col: 2,
        row: 0,
        finished: false,
    };
    animation.states.insert(ClipId::Idle, paused.clone());
    animation.clips.get_mut(&ClipId::Attack).expect("attack clip exists").looping = false;
    animation.set_clip(&ClipId::Attack);
    animation.states.get_mut(&ClipId::Attack).expect("override state exists").finished = true;

    evaluate_controller(&mut animation, &controller, &ecs, entity);
    assert_eq!(animation.current, Some(ClipId::Idle));
    assert!(!animation.controller_override);
    assert_eq!(animation.states.get(&ClipId::Idle).map(|state| state.timer), Some(paused.timer));

    Ok(())
}

#[test]
fn clip_finished_does_not_read_manual_override_completion(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(838);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.states[0].playback = ControllerPlayback::Once;
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(2),
        vec![TransitionCondition::ClipFinished],
        false,
    ));
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    animation.clips.get_mut(&ClipId::Attack).expect("attack clip exists").looping = false;
    animation.set_clip(&ClipId::Attack);
    animation.states.get_mut(&ClipId::Attack).expect("override state exists").finished = true;

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Idle));
    assert!(!animation.controller_override);
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(1))
    );
    Ok(())
}

#[test]
fn looping_manual_override_persists_until_a_transition_enters_a_state(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(835);
    let (ecs, entity) = fixture_entity();
    let definition = base_definition();
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    animation.set_clip(&ClipId::Attack);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Attack));
    assert!(animation.controller_override);
    assert_eq!(
        animation.controller_runtime.map(|runtime| runtime.state),
        Some(AnimationStateId(1))
    );
    Ok(())
}

#[test]
fn eligible_transition_supersedes_manual_override() -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(836);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(2),
        vec![component_condition(
            "active",
            ComparisonOperator::Eq,
            ConditionValue::Bool(true),
        )],
        false,
    ));
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    animation.set_clip(&ClipId::Attack);

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Run));
    assert!(!animation.controller_override);
    Ok(())
}

#[test]
fn self_transition_restarts_only_when_reentry_is_enabled(
) -> Result<(), Box<dyn std::error::Error>> {
    let id = AnimationControllerId(850);
    let (ecs, entity) = fixture_entity();
    let mut definition = base_definition();
    definition.transitions.push(state_transition(
        AnimationTransitionId(1),
        AnimationStateId(1),
        AnimationStateId(1),
        vec![component_condition(
            "active",
            ComparisonOperator::Eq,
            ConditionValue::Bool(true),
        )],
        true,
    ));
    let controller = compiled(id, &definition).map_err(std::io::Error::other)?;
    let mut animation = animation(id);
    animation.states.get_mut(&ClipId::Idle).expect("idle state exists").col = 2;

    evaluate_controller(&mut animation, &controller, &ecs, entity);

    assert_eq!(animation.current, Some(ClipId::Idle));
    assert_eq!(animation.states.get(&ClipId::Idle).map(|state| state.col), Some(0));
    Ok(())
}
