use super::*;
use engine_core::worlds::{Exit, ExitDirection};

#[test]
fn set_room_exits_cmd_add_then_undo_and_redo_restores_the_exit_list() {
    let _ctx = setup_editor("room_exit_cmd_add");
    enter_room_mode();

    let room_id = with_editor(|editor| {
        editor.cur_room_id.expect("room mode should select a room")
    });
    let exit = Exit {
        position: Vec2::new(4.0, 1.0),
        direction: ExitDirection::Right,
        layer: RoomLayer::Front,
        target_room_id: None,
    };

    push_command(Box::new(SetRoomExitsCmd::new(room_id, vec![exit])));
    apply_pending_commands();
    assert_room_exits(room_id, vec![exit]);

    request_undo();
    apply_pending_commands();
    assert_room_exits(room_id, Vec::new());

    request_redo();
    apply_pending_commands();
    assert_room_exits(room_id, vec![exit]);
}

#[test]
fn set_room_exits_cmd_replacement_undo_restores_the_previous_target() {
    let _ctx = setup_editor("room_exit_cmd_replace");
    enter_room_mode();

    let room_id = with_editor(|editor| {
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        editor
            .game
            .current_world_mut()
            .expect("world should exist")
            .get_room_mut(room_id)
            .expect("room should exist")
            .exits = vec![Exit {
            position: Vec2::new(4.0, 1.0),
            direction: ExitDirection::Right,
            layer: RoomLayer::Front,
            target_room_id: Some(RoomId(99)),
        }];
        room_id
    });
    let replacement = Exit {
        position: Vec2::new(4.0, 1.0),
        direction: ExitDirection::Right,
        layer: RoomLayer::Front,
        target_room_id: None,
    };

    push_command(Box::new(SetRoomExitsCmd::new(room_id, vec![replacement])));
    apply_pending_commands();
    assert_room_exits(room_id, vec![replacement]);

    request_undo();
    apply_pending_commands();
    assert_room_exits(
        room_id,
        vec![Exit {
            target_room_id: Some(RoomId(99)),
            ..replacement
        }],
    );

    request_redo();
    apply_pending_commands();
    assert_room_exits(room_id, vec![replacement]);
}

#[test]
fn set_room_exits_cmd_erase_keeps_other_layer_exit_and_undo_restores_both() {
    let _ctx = setup_editor("room_exit_cmd_erase_layer");
    enter_room_mode();

    let room_id = with_editor(|editor| {
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        editor
            .game
            .current_world_mut()
            .expect("world should exist")
            .get_room_mut(room_id)
            .expect("room should exist")
            .exits = vec![
            Exit {
                position: Vec2::new(4.0, 1.0),
                direction: ExitDirection::Right,
                layer: RoomLayer::Front,
                target_room_id: Some(RoomId(2)),
            },
            Exit {
                position: Vec2::new(4.0, 1.0),
                direction: ExitDirection::Right,
                layer: RoomLayer::Back,
                target_room_id: Some(RoomId(3)),
            },
        ];
        room_id
    });
    let remaining = Exit {
        position: Vec2::new(4.0, 1.0),
        direction: ExitDirection::Right,
        layer: RoomLayer::Back,
        target_room_id: Some(RoomId(3)),
    };
    let original = vec![
        Exit {
            layer: RoomLayer::Front,
            target_room_id: Some(RoomId(2)),
            ..remaining
        },
        remaining,
    ];

    push_command(Box::new(SetRoomExitsCmd::new(room_id, vec![remaining])));
    apply_pending_commands();
    assert_room_exits(room_id, vec![remaining]);

    request_undo();
    apply_pending_commands();
    assert_room_exits(room_id, original);

    request_redo();
    apply_pending_commands();
    assert_room_exits(room_id, vec![remaining]);
}

#[test]
fn room_update_exit_linking_refreshes_after_command_execute_and_undo() {
    let _ctx = setup_editor("room_exit_cmd_link_refresh");
    enter_room_mode();

    let (world_id, room_id, neighbor_id) = with_editor(|editor| {
        let world_id = editor.game.current_world_id.expect("world should exist");
        let room_id = editor.cur_room_id.expect("room mode should select a room");
        let grid_size = editor.game.current_world().grid_size;
        let neighbor_id = RoomId(2);
        let mut neighbor = Room::new(&mut editor.game.ecs, neighbor_id, grid_size);
        neighbor.position = Vec2::new(grid_size * 4.0, 0.0);
        neighbor.size = Vec2::new(4.0, 4.0);
        neighbor.exits = vec![Exit {
            position: Vec2::new(-1.0, 1.0),
            direction: ExitDirection::Left,
            layer: RoomLayer::Front,
            target_room_id: None,
        }];

        let world = editor
            .game
            .get_world_mut(world_id)
            .expect("world should exist");
        let room = world.get_room_mut(room_id).expect("room should exist");
        room.position = Vec2::ZERO;
        room.size = Vec2::new(4.0, 4.0);
        world.add_room(neighbor);
        (world_id, room_id, neighbor_id)
    });
    let exit = Exit {
        position: Vec2::new(4.0, 1.0),
        direction: ExitDirection::Right,
        layer: RoomLayer::Front,
        target_room_id: None,
    };

    push_command(Box::new(SetRoomExitsCmd::new(room_id, vec![exit])));
    apply_pending_commands();
    with_editor(|editor| {
        editor
            .game
            .get_world_mut(world_id)
            .expect("world should exist")
            .link_all_room_exits();
        assert_eq!(
            editor
                .game
                .get_world(world_id)
                .unwrap()
                .get_room(room_id)
                .unwrap()
                .exits[0]
                .target_room_id,
            Some(neighbor_id)
        );
    });

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        editor
            .game
            .get_world_mut(world_id)
            .expect("world should exist")
            .link_all_room_exits();
        assert!(editor
            .game
            .get_world(world_id)
            .unwrap()
            .get_room(room_id)
            .unwrap()
            .exits
            .is_empty());
        assert_eq!(
            editor
                .game
                .get_world(world_id)
                .unwrap()
                .get_room(neighbor_id)
                .unwrap()
                .exits[0]
                .target_room_id,
            None
        );
    });
}

fn assert_room_exits(room_id: RoomId, expected: Vec<Exit>) {
    with_editor(|editor| {
        assert_eq!(
            editor
                .game
                .current_world()
                .get_room(room_id)
                .expect("room should exist")
                .exits,
            expected
        );
    });
}
