use super::*;
use engine_core::worlds::RoomLayer;

fn assert_placement(
    room_id: RoomId,
    layer: RoomLayer,
    cell: (usize, usize),
    expected: Option<TilePlacement>,
) {
    with_editor(|editor| {
        assert_eq!(
            editor.game.ecs.tile_placement_at(room_id, layer, cell.0, cell.1),
            expected
        );
    });
}

fn assert_solid(room_id: RoomId, layer: RoomLayer, cell: (usize, usize), expected: Option<bool>) {
    with_editor(|editor| {
        let actual = editor
            .game
            .ecs
            .tile_entity_at(room_id, layer, cell.0, cell.1)
            .and_then(|entity| editor.game.ecs.get::<Solid>(entity))
            .map(|solid| solid.0);
        assert_eq!(actual, expected);
    });
}

#[test]
fn tile_stroke_cmd_when_multiple_cells_are_changed_then_undo_restores_and_redo_reapplies_all_state() {
    let _ctx = setup_editor("tile_stroke_cmd");
    enter_room_mode();

    let (room_id, original_id, painted_id) = with_editor(|editor| {
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        let original_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(10),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        });
        let painted_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(11),
            components: vec![tile_definition_component_snapshot(Solid(false))],
        });
        (room_id, original_id, painted_id)
    });
    let original_first = TilePlacement::new(original_id, 1, 2);
    let original_second = TilePlacement::new(original_id, 2, 2);
    let painted_first = TilePlacement::new(painted_id, 1, 2);
    let painted_third = TilePlacement::new(painted_id, 3, 2);

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![
            change((1, 2), None, Some(original_first)),
            change((2, 2), None, Some(original_second)),
        ],
    )));
    apply_pending_commands();

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![
            change((1, 2), Some(original_first), Some(painted_first)),
            change((2, 2), Some(original_second), None),
            change((3, 2), None, Some(painted_third)),
        ],
    )));
    apply_pending_commands();

    assert_placement(room_id, RoomLayer::Front, (1, 2), Some(painted_first));
    assert_placement(room_id, RoomLayer::Front, (2, 2), None);
    assert_placement(room_id, RoomLayer::Front, (3, 2), Some(painted_third));
    assert_solid(room_id, RoomLayer::Front, (1, 2), Some(false));
    assert_solid(room_id, RoomLayer::Front, (2, 2), None);
    assert_solid(room_id, RoomLayer::Front, (3, 2), Some(false));

    request_undo();
    apply_pending_commands();

    assert_placement(room_id, RoomLayer::Front, (1, 2), Some(original_first));
    assert_placement(room_id, RoomLayer::Front, (2, 2), Some(original_second));
    assert_placement(room_id, RoomLayer::Front, (3, 2), None);
    assert_solid(room_id, RoomLayer::Front, (1, 2), Some(true));
    assert_solid(room_id, RoomLayer::Front, (2, 2), Some(true));
    assert_solid(room_id, RoomLayer::Front, (3, 2), None);

    request_redo();
    apply_pending_commands();

    assert_placement(room_id, RoomLayer::Front, (1, 2), Some(painted_first));
    assert_placement(room_id, RoomLayer::Front, (2, 2), None);
    assert_placement(room_id, RoomLayer::Front, (3, 2), Some(painted_third));
    assert_solid(room_id, RoomLayer::Front, (1, 2), Some(false));
    assert_solid(room_id, RoomLayer::Front, (2, 2), None);
    assert_solid(room_id, RoomLayer::Front, (3, 2), Some(false));
}

#[test]
fn tile_stroke_cmd_targets_only_its_specified_layer() {
    let _ctx = setup_editor("tile_stroke_cmd_requested_layer");
    enter_room_mode();

    let (room_id, front_id, back_id) = with_editor(|editor| {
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
        let front_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(12),
            components: Vec::new(),
        });
        let back_id = editor.game.tile_registry.insert(TileDef {
            sprite_id: SpriteId(13),
            components: Vec::new(),
        });
        (room_id, front_id, back_id)
    });
    let front = TilePlacement::new(front_id, 4, 5);
    let back = TilePlacement::new(back_id, 4, 5);

    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Front,
        vec![change((4, 5), None, Some(front))],
    )));
    apply_pending_commands();
    push_command(Box::new(SetTilePlacementsCmd::new(
        room_id,
        RoomLayer::Back,
        vec![change((4, 5), None, Some(back))],
    )));
    apply_pending_commands();

    assert_placement(room_id, RoomLayer::Front, (4, 5), Some(front));
    assert_placement(room_id, RoomLayer::Back, (4, 5), Some(back));

    request_undo();
    apply_pending_commands();

    assert_placement(room_id, RoomLayer::Front, (4, 5), Some(front));
    assert_placement(room_id, RoomLayer::Back, (4, 5), None);
}
