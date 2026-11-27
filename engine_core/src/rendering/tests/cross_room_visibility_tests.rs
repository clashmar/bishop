use super::*;
use bishop::vec2;
use crate::ecs::Transform;
use crate::rendering::test_support::{make_vertical_spillover_fixture, room_visibility_context};
use crate::worlds::test_utils::make_room;
use crate::worlds::{Exit, ExitDirection, RoomId, RoomLayer, World, WorldId};

#[test]
fn collect_interpolated_room_layer_maps_front_skips_entities_outside_the_room_index() {
    let room_id = RoomId(1);
    let other_room = RoomId(2);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![
            make_room(Some(1), 0.0, 0.0, 4.0, 4.0),
            make_room(Some(2), 80.0, 0.0, 4.0, 4.0),
        ],
        16.0,
    );
    let mut ecs = Ecs::default();

    let visible = ecs.create_entity()
        .with(Transform::default())
        .with_current_room(room_id)
        .finish();

    ecs.create_entity()
        .with(Transform::default())
        .with_current_room(other_room)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let layers = layer_maps.for_layer(RoomLayer::Front);

    assert!(layers
        .values()
        .flat_map(|layer| &layer.items)
        .any(|item| matches!(item, LayerDrawItem::Entity { entity, .. } if *entity == visible)));
}

#[test]
fn cross_room_visibility_collect_interpolated_room_layer_maps_front_excludes_other_room_entity_at_non_exit_boundary() {
    let (world, ecs, entity, room_id) = make_vertical_spillover_fixture(vec2(32.0, 64.0), None);

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let layers = layer_maps.for_layer(RoomLayer::Front);

    assert!(!layers.values().flat_map(|layer| &layer.items).any(|item| matches!(item, LayerDrawItem::Entity { entity: id, .. } if *id == entity)));
}

#[test]
fn cross_room_visibility_collect_interpolated_room_layer_maps_front_includes_other_room_entity_through_exit_cell() {
    let (world, ecs, entity, room_id) = make_vertical_spillover_fixture(
        vec2(32.0, 64.0),
        Some(Exit {
            position: vec2(1.0, 4.0),
            direction: ExitDirection::Down,
            layer: RoomLayer::Front,
            target_room_id: Some(RoomId(2)),
        }),
    );

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let layers = layer_maps.for_layer(RoomLayer::Front);

    assert!(layers.values().flat_map(|layer| &layer.items).any(|item| matches!(item, LayerDrawItem::Entity { entity: id, .. } if *id == entity)));
}

#[test]
fn cross_room_visibility_collect_interpolated_room_layer_maps_front_excludes_other_room_entity_once_fully_outside() {
    let (world, ecs, entity, room_id) = make_vertical_spillover_fixture(vec2(32.0, 96.0), None);

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let layers = layer_maps.for_layer(RoomLayer::Front);

    assert!(!layers.values().flat_map(|layer| &layer.items).any(|item| matches!(item, LayerDrawItem::Entity { entity: id, .. } if *id == entity)));
}
