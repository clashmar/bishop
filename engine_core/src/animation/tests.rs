use super::*;
use crate::animation::controller::{
    AnimationControllerId, AnimationControllerRuntime, AnimationStateId, ControllerPlayback,
};
use crate::worlds::room::RoomId;
use bishop::prelude::*;
use crate::ecs::*;
use crate::assets::*;
use std::collections::{HashMap, HashSet};
use strum::IntoEnumIterator;

struct PanicLoader;

impl TextureLoader for PanicLoader {
    fn load_texture_from_bytes(&self, _data: &[u8]) -> Result<Texture2D, String> {
        panic!("test should use cached animation sprites")
    }

    fn load_texture_from_path(&self, _path: &str) -> Result<Texture2D, String> {
        panic!("test should use cached animation sprites")
    }

    fn empty_texture(&self) -> Texture2D {
        panic!("test should use cached animation sprites")
    }
}

#[test]
fn updates_explicit_entities_without_current_room() {
    let loader = PanicLoader;
    let mut ecs = Ecs::default();
    let mut asset_registry = AssetRegistry::default();
    let mut sprite_manager = SpriteManager::default();
    let entity = ecs.create_entity().with(Transform::default()).finish();
    let mut animation = Animation {
        clips: HashMap::from([(ClipId::Idle, ClipDef::default())]),
        current: Some(ClipId::Idle),
        sprite_cache: HashMap::from([(ClipId::Idle, SpriteId(7))]),
        ..Default::default()
    };
    animation.init_runtime();
    ecs.add_component_to_entity(entity, animation);

    update_entity_animations(
        &loader,
        &mut ecs,
        &mut asset_registry,
        &mut sprite_manager,
        0.3,
        &HashSet::from([entity]),
    );

    let frame = ecs
        .get::<CurrentFrame>(entity)
        .expect("explicit entity animation should produce a frame");
    assert_eq!(frame.clip_id, ClipId::Idle);
    assert_eq!(frame.col, 1);
    assert_eq!(frame.row, 0);
    assert_eq!(frame.sprite_id, SpriteId(7));
}

fn advance_test_animation(mut animation: Animation, dt: f32) -> (Animation, CurrentFrame) {
    let loader = PanicLoader;
    let entity = Entity(900);
    let mut ecs = Ecs::default();
    let mut asset_registry = AssetRegistry::default();
    let mut sprite_manager = SpriteManager::default();
    if animation.states.is_empty() {
        animation.init_runtime();
    }
    let clip_id = animation.current.clone().expect("test clip is active");
    animation.sprite_cache.insert(clip_id, SpriteId(7));
    ecs.add_component_to_entity(entity, animation);

    update_entity_animations(
        &loader,
        &mut ecs,
        &mut asset_registry,
        &mut sprite_manager,
        dt,
        &HashSet::from([entity]),
    );

    (
        ecs.get::<Animation>(entity)
            .expect("animation remains in ECS")
            .clone(),
        ecs.get::<CurrentFrame>(entity)
            .expect("animation publishes a frame")
            .clone(),
    )
}

#[test]
fn controller_once_playback_finishes_even_when_clip_loops() {
    let controller_id = AnimationControllerId(900);
    let clip = ClipDef {
        cols: 2,
        fps: 1.0,
        looping: true,
        ..Default::default()
    };
    let animation = Animation {
        clips: HashMap::from([(ClipId::Idle, clip)]),
        current: Some(ClipId::Idle),
        controller: Some(controller_id),
        controller_runtime: Some(AnimationControllerRuntime {
            controller_id,
            state: AnimationStateId(1),
            playback: ControllerPlayback::Once,
        }),
        ..Default::default()
    };

    let (animation, frame) = advance_test_animation(animation, 3.0);

    assert!(animation.states.get(&ClipId::Idle).is_some_and(|state| state.finished));
    assert_eq!(frame.col, 1);
}

#[test]
fn controller_loop_playback_wraps_even_when_clip_is_one_shot() {
    let controller_id = AnimationControllerId(901);
    let clip = ClipDef {
        cols: 2,
        fps: 1.0,
        looping: false,
        ..Default::default()
    };
    let animation = Animation {
        clips: HashMap::from([(ClipId::Idle, clip)]),
        current: Some(ClipId::Idle),
        controller: Some(controller_id),
        controller_runtime: Some(AnimationControllerRuntime {
            controller_id,
            state: AnimationStateId(1),
            playback: ControllerPlayback::Loop,
        }),
        ..Default::default()
    };

    let (animation, frame) = advance_test_animation(animation, 3.0);

    assert!(!animation.states.get(&ClipId::Idle).is_some_and(|state| state.finished));
    assert_eq!(frame.col, 1);
}

#[test]
fn controller_loop_playback_clears_stale_finished_state() {
    let controller_id = AnimationControllerId(903);
    let animation = Animation {
        clips: HashMap::from([(ClipId::Idle, ClipDef::default())]),
        current: Some(ClipId::Idle),
        controller: Some(controller_id),
        controller_runtime: Some(AnimationControllerRuntime {
            controller_id,
            state: AnimationStateId(1),
            playback: ControllerPlayback::Loop,
        }),
        ..Default::default()
    };
    let mut animation = animation;
    animation.init_runtime();
    animation.states.get_mut(&ClipId::Idle).expect("idle state exists").finished = true;

    let (animation, _) = advance_test_animation(animation, 0.0);

    assert!(!animation.states.get(&ClipId::Idle).is_some_and(|state| state.finished));
}

#[test]
fn manual_override_uses_its_clip_loop_flag_instead_of_controller_policy() {
    let controller_id = AnimationControllerId(902);
    let clip = ClipDef {
        cols: 2,
        fps: 1.0,
        looping: true,
        ..Default::default()
    };
    let animation = Animation {
        clips: HashMap::from([(ClipId::Idle, clip.clone()), (ClipId::Run, clip)]),
        current: Some(ClipId::Run),
        controller: Some(controller_id),
        controller_runtime: Some(AnimationControllerRuntime {
            controller_id,
            state: AnimationStateId(1),
            playback: ControllerPlayback::Once,
        }),
        controller_override: true,
        ..Default::default()
    };

    let (animation, _) = advance_test_animation(animation, 3.0);

    assert!(!animation.states.get(&ClipId::Run).is_some_and(|state| state.finished));
}

#[test]
fn clip_names_drive_asset_filenames_and_import_mapping() {
    use super::clip_id_helpers::{clip_id_from_name, json_filename, sprite_filename};

    let builtins =
        ClipId::iter().filter(|clip_id| !matches!(clip_id, ClipId::Custom(_) | ClipId::New));

    for clip_id in builtins.chain([ClipId::Custom("Fidget".to_string()), ClipId::New]) {
        let label = clip_id.canonical_name();
        assert_eq!(json_filename(&clip_id), format!("{label}.json"));

        if clip_id == ClipId::New {
            assert_eq!(sprite_filename(&clip_id), None);
        } else {
            assert_eq!(sprite_filename(&clip_id), Some(format!("{label}.png")));
            assert_eq!(clip_id_from_name(&label), clip_id);
        }
    }

    assert_eq!(
        clip_id_from_name(&ClipId::New.canonical_name()),
        ClipId::Custom(ClipId::New.canonical_name())
    );
}

#[test]
fn generated_animations_lua_uses_canonical_clip_names() {
    let idle = ClipId::Idle.canonical_name();
    let jump = ClipId::Jump.canonical_name();
    let lua = generate_animations_lua(&[
        idle.clone(),
        "My Clip".to_string(),
        jump,
        "My Clip".to_string(),
    ]);

    for clip_id in
        ClipId::iter().filter(|clip_id| !matches!(clip_id, ClipId::Custom(_) | ClipId::New))
    {
        let label = clip_id.canonical_name();
        let expected_line = format!("    {label} = \"{label}\",");
        assert_eq!(lua.matches(&expected_line).count(), 1);
    }

    assert_eq!(lua.matches("    MyClip = \"My Clip\",").count(), 1);
}

#[test]
fn animation_entities_for_room_include_player_only_when_a_proxy_is_present() {
    let mut ecs = Ecs::default();
    let room_id = RoomId(7);
    let other_room_id = RoomId(8);
    let room_entity = ecs
        .create_entity()
        .with_current_room(room_id)
        .finish();
    let room_proxy = ecs
        .create_entity()
        .with(PlayerProxy)
        .with_current_room(room_id)
        .finish();
    let player = ecs
        .create_entity()
        .with(Player)
        .with_current_room(other_room_id)
        .finish();
    let other_room_proxy = ecs
        .create_entity()
        .with(PlayerProxy)
        .with_current_room(other_room_id)
        .finish();
    let other_room_entity = ecs
        .create_entity()
        .with_current_room(other_room_id)
        .finish();

    assert_eq!(
        animation_entities_for_room(&ecs, room_id),
        HashSet::from([room_entity, room_proxy, player])
    );
    assert!(!animation_entities_for_room(&ecs, room_id).contains(&other_room_proxy));
    assert!(!animation_entities_for_room(&ecs, room_id).contains(&other_room_entity));
}
