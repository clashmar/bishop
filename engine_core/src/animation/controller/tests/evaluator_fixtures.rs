use super::super::loader_tests;
use super::*;
use crate::animation::clips::ClipDef;
use crate::animation::ClipId;
use crate::ecs::component::comp_type_name;
use crate::ecs::{Animation, Ecs, Entity};
use ecs_component::ecs_component;
use reflect_derive::{Reflect, ReflectEnum as ReflectEnumDerive};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, ReflectEnumDerive)]
#[serde(rename_all = "snake_case")]
pub(super) enum TestMode {
    #[default]
    Idle,
    Active,
}

#[ecs_component(lua_api = false)]
#[derive(Clone, Deserialize, Default, Serialize)]
pub(super) struct UnreflectedConditionFixture {
    active: bool,
}

#[ecs_component(lua_api = false, condition_reflection)]
#[derive(Clone, Deserialize, Default, Reflect, Serialize)]
pub(super) struct ConditionFixture {
    pub(super) active: bool,
    lives: i32,
    speed: f32,
    label: String,
    mode: TestMode,
}

pub(super) fn fixture_entity() -> (Ecs, Entity) {
    let mut ecs = Ecs::default();
    let entity = Entity(810);
    ecs.add_component_to_entity(
        entity,
        ConditionFixture {
            active: true,
            lives: 5,
            speed: 2.5,
            label: "ready".to_owned(),
            mode: TestMode::Active,
        },
    );
    (ecs, entity)
}

pub(super) fn base_definition() -> AnimationController {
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
                name: "Run".to_owned(),
                clip: ClipId::Run,
                playback: ControllerPlayback::Loop,
                position: ControllerNodePosition { x: 80.0, y: 0.0 },
            },
            AnimationState {
                id: AnimationStateId(3),
                name: "Attack".to_owned(),
                clip: ClipId::Attack,
                playback: ControllerPlayback::Once,
                position: ControllerNodePosition { x: 160.0, y: 0.0 },
            },
        ],
        transitions: Vec::new(),
    }
}

pub(super) fn component_condition(
    field_name: &str,
    operator: ComparisonOperator,
    value: ConditionValue,
) -> TransitionCondition {
    TransitionCondition::ComponentField {
        component_type: comp_type_name::<ConditionFixture>().to_owned(),
        field_name: field_name.to_owned(),
        operator,
        value,
    }
}

pub(super) fn state_transition(
    id: AnimationTransitionId,
    source: AnimationStateId,
    target: AnimationStateId,
    conditions: Vec<TransitionCondition>,
    reenter: bool,
) -> AnimationTransition {
    AnimationTransition {
        id,
        source: TransitionSource::State(source),
        target,
        conditions,
        reenter,
    }
}

pub(super) fn compiled(
    id: AnimationControllerId,
    definition: &AnimationController,
) -> Result<CompiledController, String> {
    let (registry, _, source) = loader_tests::register_controller(id, definition)
        .map_err(|error| error.to_string())?;
    let mut manager = AnimationControllerManager::default();
    manager
        .get_or_load(id, &registry, Some(&source))
        .cloned()
        .map_err(|diagnostic| diagnostic.message.clone())
}

pub(super) fn animation(id: AnimationControllerId) -> Animation {
    let mut animation = Animation {
        clips: HashMap::from([
            (ClipId::Idle, ClipDef::default()),
            (ClipId::Run, ClipDef::default()),
            (ClipId::Attack, ClipDef::default()),
        ]),
        controller: Some(id),
        ..Default::default()
    };
    animation.init_runtime();
    animation
}
