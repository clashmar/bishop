use super::*;
use bishop::{vec2, Rect};
use crate::animation::{ClipDef, ClipId};
use crate::ecs::{
    Animation, CurrentFrame, Glow, Pivot, Player, PlayerProxy, PointLight,
    LightingLayerScope, Sprite, SpriteId, Transform,
};
use crate::rendering::test_support::room_visibility_context;
use crate::worlds::test_utils::make_room;
use crate::worlds::{RoomId, World, WorldId};

#[test]
fn collect_interpolated_room_layer_maps_same_z_orders_lower_entity_id_first() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut ecs = Ecs::default();

    let lower = ecs.create_entity()
        .with(Transform {
            z: 3,
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();
    let higher = ecs.create_entity()
        .with(Transform {
            position: vec2(16.0, 0.0),
            z: 3,
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let entities = layer_maps
        .for_layer(RoomLayer::Front)
        .get(&3)
        .unwrap()
        .items
        .iter()
        .filter_map(|item| match item {
            LayerDrawItem::Entity { entity, .. } => Some(*entity),
            LayerDrawItem::Particle { .. } => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(entities, vec![lower, higher]);
}

#[test]
fn collect_interpolated_room_layer_maps_point_light_uses_interpolated_position_and_own_layer() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            position: vec2(10.0, 8.0),
            z: 2,
            ..Default::default()
        })
        .with(PointLight {
            offset: vec2(3.0, -1.0),
            settings: crate::ecs::LightSettings {
                layer_scope: LightingLayerScope::AllVisibleLayers,
                ..Default::default()
            },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Back)
        .finish();
    let prev_positions = HashMap::from([(entity, vec2(2.0, 4.0))]);

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        0.5,
        Some(&prev_positions),
        None,
    );

    let front_light_count = layer_maps
        .for_layer(RoomLayer::Front)
        .get(&2)
        .map_or(0, |layer| layer.lighting.lights.len());
    let back_light = layer_maps
        .for_layer(RoomLayer::Back)
        .get(&2)
        .and_then(|layer| layer.lighting.lights.first());

    assert_eq!(front_light_count, 0);
    let back_light = back_light.expect("point light should be collected on its owner layer");
    assert_eq!(back_light.entity, entity);
    match back_light.source {
        crate::rendering::lighting::CollectedLightSource::Point { light, center } => {
            assert_eq!(center, vec2(9.0, 5.0));
            assert_eq!(light.settings.layer_scope, LightingLayerScope::AllVisibleLayers);
        }
        _ => panic!("collected source should remain a point light"),
    }
}

#[test]
fn collect_interpolated_room_layer_maps_point_lights_are_sorted_by_entity_id() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    let first = ecs
        .create_entity()
        .with(Transform {
            z: 2,
            ..Default::default()
        })
        .with(PointLight::default())
        .finish();
    let second = ecs
        .create_entity()
        .with(Transform {
            z: 2,
            ..Default::default()
        })
        .with(PointLight::default())
        .finish();
    ecs.set_current_room_layer(second, room_id, RoomLayer::Front);
    ecs.set_current_room_layer(first, room_id, RoomLayer::Front);

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let lights = layer_maps
        .for_layer(RoomLayer::Front)
        .get(&2)
        .map(|layer| {
            layer
                .lighting
                .lights
                .iter()
                .map(|light| light.entity)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    assert_eq!(lights, vec![first, second]);
}

#[test]
fn collect_interpolated_room_layer_maps_emission_uses_complete_static_sprite() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    ecs.create_entity()
        .with(Transform {
            position: vec2(10.0, 8.0),
            z: 2,
            pivot: Pivot::TopLeft,
            ..Default::default()
        })
        .with(Sprite { sprite: SpriteId(17) })
        .with(Glow::default())
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        16.0,
        None,
        None,
    );
    let resolved = layer_maps
        .for_layer(RoomLayer::Front)
        .get(&2)
        .and_then(|layer| layer.lighting.glows.first())
        .map(|glow| glow.source.clone())
        .expect("static sprite should provide the displayed Glow visual");

    assert_eq!(resolved.sprite_id, SpriteId(17));
    assert_eq!(resolved.source_rect, Rect::new(0.0, 0.0, 16.0, 16.0));
    assert_eq!(resolved.destination, Rect::new(10.0, 8.0, 16.0, 16.0));
}

#[test]
fn collect_interpolated_room_layer_maps_emission_uses_animated_player_visual_glow() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    let player = ecs.create_entity()
        .with(Player)
        .with(Animation {
            clips: HashMap::from([(
                ClipId::Idle,
                ClipDef {
                    cols: 3,
                    rows: 1,
                    frame_size: vec2(8.0, 8.0),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        })
        .with(CurrentFrame {
            clip_id: ClipId::Idle,
            col: 2,
            row: 0,
            sprite_id: SpriteId(17),
            frame_size: vec2(8.0, 8.0),
            ..Default::default()
        })
        .with(Glow::default())
        .finish();
    ecs.create_entity()
        .with(Transform {
            position: vec2(8.0, 8.0),
            ..Default::default()
        })
        .with(PlayerProxy)
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let glows = layer_maps
        .for_layer(RoomLayer::Front)
        .values()
        .flat_map(|layer| &layer.lighting.glows)
        .collect::<Vec<_>>();

    assert_eq!(glows.len(), 1);
    assert_eq!(glows[0].entity, player);
    assert_eq!(glows[0].source.sprite_id, SpriteId(17));
    assert_eq!(glows[0].source.source_rect, Rect::new(16.0, 0.0, 8.0, 8.0));
}

#[test]
fn collect_interpolated_room_layer_maps_emission_falls_back_to_sprite_without_current_frame() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    ecs.create_entity()
        .with(Transform {
            pivot: Pivot::TopLeft,
            ..Default::default()
        })
        .with(Sprite { sprite: SpriteId(17) })
        .with(Animation {
            clips: HashMap::from([(ClipId::Idle, ClipDef::default())]),
            ..Default::default()
        })
        .with(Glow::default())
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let resolved = layer_maps
        .for_layer(RoomLayer::Front)
        .values()
        .flat_map(|layer| &layer.lighting.glows)
        .next()
        .map(|glow| glow.source.clone())
        .expect("static sprite should back the animation when CurrentFrame is missing");

    assert_eq!(resolved.sprite_id, SpriteId(17));
    assert_eq!(resolved.source_rect, Rect::new(0.0, 0.0, 16.0, 16.0));
    assert_eq!(resolved.destination, Rect::new(0.0, 0.0, 16.0, 16.0));
}
