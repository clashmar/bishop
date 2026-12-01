use super::*;
use engine_core::worlds::{BackRoomLayer, RoomLayer};

#[test]
fn set_tile_placements_cmd_when_placed_then_runtime_components_apply_and_undo_restores_previous_state() {
    let _ctx = setup_editor("tile_placement_cmd");
    enter_room_mode();

    let (room_id, tile_id) = with_editor(|editor| {
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        let tile_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(5),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        });
        (room_id, tile_id)
    });
    let placement = TilePlacement::new(tile_id, 2, 3);

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![change((2, 3), None, Some(placement))],
    )));
    apply_pending_commands();

    with_editor(|editor| {
        let entity = editor
            .game
            .ecs
            .tile_entity_at(room_id, RoomLayer::Front, 2, 3)
            .expect("tile placement should exist after execute");
        let placed = editor
            .game
            .ecs
            .tile_placement_at(room_id, RoomLayer::Front, 2, 3)
            .expect("tile placement should resolve through the room and cell index");

        assert_eq!(placed, placement);
        assert!(editor.game.ecs.get::<Solid>(entity).is_some_and(|solid| solid.0));
    });

    request_undo();
    apply_pending_commands();

    with_editor(|editor| {
        assert_eq!(editor.game.ecs.tile_entity_at(room_id, RoomLayer::Front, 2, 3), None);
    });
}

#[test]
fn set_tile_placements_cmd_targets_the_requested_layer() {
    let _ctx = setup_editor("tile_placement_cmd_requested_layer");
    enter_room_mode();

    let (room_id, front_tile_id, back_tile_id) = with_editor(|editor| {
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        editor
            .game
            .current_world_mut()
            .expect("world should exist")
            .get_room_mut(room_id)
            .expect("room should exist")
            .current_variant_mut()
            .layers
            .back = Some(BackRoomLayer::default());
        let front_tile_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(7),
            components: Vec::new(),
        });
        let back_tile_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(8),
            components: Vec::new(),
        });
        (room_id, front_tile_id, back_tile_id)
    });
    let front_placement = TilePlacement::new(front_tile_id, 4, 5);
    let back_placement = TilePlacement::new(back_tile_id, 4, 5);

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![change((4, 5), None, Some(front_placement))],
    )));
    apply_pending_commands();
    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Back,
        vec![change((4, 5), None, Some(back_placement))],
    )));
    apply_pending_commands();

    with_editor(|editor| {
        assert_eq!(
            editor.game.ecs.tile_placement_at(room_id, RoomLayer::Front, 4, 5),
            Some(front_placement)
        );
        assert_eq!(
            editor.game.ecs.tile_placement_at(room_id, RoomLayer::Back, 4, 5),
            Some(back_placement)
        );
    });
}

#[test]
fn set_tile_placements_cmd_when_one_linked_tile_is_cleared_then_sibling_placement_stays_intact() {
    let _ctx = setup_editor("tile_placement_sibling_independence");
    enter_room_mode();

    let (room_id, tile_id) = with_editor(|editor| {
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        let tile_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(6),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        });
        (room_id, tile_id)
    });
    let first = TilePlacement::new(tile_id, 1, 1);
    let sibling = TilePlacement::new(tile_id, 2, 1);

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![
            change((1, 1), None, Some(first)),
            change((2, 1), None, Some(sibling)),
        ],
    )));
    apply_pending_commands();

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![change((1, 1), Some(first), None)],
    )));
    apply_pending_commands();

    with_editor(|editor| {
        assert_eq!(editor.game.ecs.tile_entity_at(room_id, RoomLayer::Front, 1, 1), None);

        let sibling_entity = editor
            .game
            .ecs
            .tile_entity_at(room_id, RoomLayer::Front, 2, 1)
            .expect("sibling placement should remain after clearing one linked tile");
        assert!(editor
            .game
            .ecs
            .get::<Solid>(sibling_entity)
            .is_some_and(|solid| solid.0));
    });
}
