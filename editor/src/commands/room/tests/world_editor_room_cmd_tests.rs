use super::{
    apply_pending_commands, enter_room_mode, push_command, request_redo, request_undo, setup_editor,
    with_editor,
};
use crate::commands::room::{CreateRoomCmd, DeleteRoomsCmd, RenameRoomCmd};
use crate::world::world_editor::WorldEditor;
use bishop::prelude::Vec2;
use engine_core::ecs::{capture_entity, CurrentRoom, Ecs, Entity, EntitySnapshot, Transform};
use engine_core::worlds::{Room, RoomId, World};
use std::collections::HashSet;

const CREATED_ROOM_NAME: &str = "Created room";

#[test]
fn execute_undo_redo_room_create_restores_identical_room_and_entities() {
    let _context = setup_editor("world-editor-create-room-command");
    enter_room_mode();
    let world_id = with_editor(|editor| test_value(editor.game.current_world_id));
    let position = Vec2::new(4096.0, 4096.0);
    let size = Vec2::new(4.0, 3.0);

    push_command(Box::new(CreateRoomCmd::new(
        world_id,
        CREATED_ROOM_NAME.to_owned(),
        position,
        size,
    )));
    apply_pending_commands();

    let (room_id, room_entities, entity_state) = with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        let room = test_value(
            world
                .rooms()
                .iter()
                .find(|room| room.name == CREATED_ROOM_NAME),
        );
        let room_id = room.id;
        let singleton = room.singleton;
        let mut entities: HashSet<Entity> = editor
            .game
            .ecs
            .entities_in_room(room_id)
            .iter()
            .copied()
            .collect();
        entities.insert(singleton);
        assert_eq!(room.position, position);
        assert_eq!(room.size, size);
        assert_eq!(world.room_at(position + Vec2::ONE), Some(room_id));
        let entity_state = capture_entities(&mut editor.game.ecs, &entities);
        (room_id, entities, entity_state)
    });

    request_undo();
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        assert!(world.get_room(room_id).is_none());
        for entity in &room_entities {
            assert!(editor.game.ecs.get::<CurrentRoom>(*entity).is_none());
        }
    });

    request_redo();
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        let room = test_value(world.get_room(room_id));
        let mut entities: HashSet<Entity> = editor
            .game
            .ecs
            .entities_in_room(room_id)
            .iter()
            .copied()
            .collect();
        entities.insert(room.singleton);

        assert_eq!(room.name, CREATED_ROOM_NAME);
        assert_eq!(room.position, position);
        assert_eq!(room.size, size);
        assert_eq!(entities, room_entities);
        assert_eq!(world.room_at(position + Vec2::ONE), Some(room_id));
        assert_eq!(
            capture_entities(&mut editor.game.ecs, &entities),
            entity_state
        );
    });
}

#[test]
fn execute_undo_redo_room_delete_restores_identical_rooms_and_entities() {
    let _context = setup_editor("world-editor-delete-rooms-command");
    enter_room_mode();
    let (world_id, base_room_id, base_position, base_size) = with_editor(|editor| {
        let world_id = test_value(editor.game.current_world_id);
        let world = test_value(editor.game.get_world_mut(world_id));
        world.grid_size = 1.0;
        let room = test_value(world.rooms().first());
        (world_id, room.id, room.position, room.size)
    });
    let first_position = base_position + Vec2::new(0.0, base_size.y);
    let second_position = first_position + Vec2::new(0.0, base_size.y);
    let first_room_id = with_editor(|editor| {
        WorldEditor::new().create_new_room(
            &mut editor.game,
            "First deleted room",
            first_position,
            base_size,
        )
    });
    let second_room_id = with_editor(|editor| {
        WorldEditor::new().create_new_room(
            &mut editor.game,
            "Second deleted room",
            second_position,
            base_size,
        )
    });
    let before = with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        let room_order: Vec<RoomId> = world.rooms().iter().map(|room| room.id).collect();
        let rooms: Vec<_> = [first_room_id, second_room_id]
            .into_iter()
            .map(|room_id| test_value(world.get_room(room_id)).clone())
            .collect();
        let mut entities = HashSet::new();
        for room_id in [first_room_id, second_room_id] {
            entities.extend(
                editor
                    .game
                    .ecs
                    .entities_in_room(room_id)
                    .iter()
                    .copied(),
            );
            entities.insert(test_value(world.get_room(room_id)).singleton);
        }
        let entity_state = capture_entities(&mut editor.game.ecs, &entities);
        (room_order, rooms, entities, entity_state)
    });
    assert!(with_editor(|editor| test_value(
        editor
            .game
            .current_world()
            .get_room(base_room_id)
    )
    .adjacent_rooms
    .contains(&first_room_id)));

    push_command(Box::new(DeleteRoomsCmd::new(
        world_id,
        vec![first_room_id, second_room_id],
    )));
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        assert!(world.get_room(first_room_id).is_none());
        assert!(world.get_room(second_room_id).is_none());
        assert_eq!(world.room_at(first_position + Vec2::ONE), None);
        assert_eq!(world.room_at(second_position + Vec2::ONE), None);
        assert!(!test_value(world.get_room(base_room_id))
            .adjacent_rooms
            .contains(&first_room_id));
    });

    request_undo();
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        let room_order: Vec<RoomId> = world.rooms().iter().map(|room| room.id).collect();
        assert_eq!(room_order, before.0);
        assert!(test_value(world.get_room(base_room_id))
            .adjacent_rooms
            .contains(&first_room_id));
        for expected_room in &before.1 {
            let actual_room = test_value(world.get_room(expected_room.id));
            assert_eq!(actual_room.name, expected_room.name);
            assert_room_matches_except_name(actual_room, expected_room);
        }
        let mut entities = HashSet::new();
        for room_id in [first_room_id, second_room_id] {
            entities.extend(
                editor
                    .game
                    .ecs
                    .entities_in_room(room_id)
                    .iter()
                    .copied(),
            );
            entities.insert(test_value(world.get_room(room_id)).singleton);
        }
        assert_eq!(entities, before.2);
        assert_eq!(world.room_at(first_position + Vec2::ONE), Some(first_room_id));
        assert_eq!(world.room_at(second_position + Vec2::ONE), Some(second_room_id));
        assert_eq!(capture_entities(&mut editor.game.ecs, &entities), before.3);
    });

    request_redo();
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(world_id));
        assert!(world.get_room(first_room_id).is_none());
        assert!(world.get_room(second_room_id).is_none());
        assert_eq!(world.room_at(first_position + Vec2::ONE), None);
        assert_eq!(world.room_at(second_position + Vec2::ONE), None);
    });
}

#[test]
fn execute_delete_with_other_world_entities_leaves_them_unchanged() {
    let _context = setup_editor("world-editor-delete-room-world-scope");
    let (world_id, room_id) = with_editor(|editor| {
        let world_id = test_value(editor.game.current_world_id);
        let room_id = test_value(editor.game.current_world().rooms().first()).id;
        (world_id, room_id)
    });
    let (other_world_id, other_room_id, entity_id, original_position) = with_editor(|editor| {
        let other_world_id = editor.game.id_allocator.allocate_world_id();
        let other_room_id = editor.game.id_allocator.allocate_room_id();
        let mut other_world = World::new(other_world_id, "Other world".to_owned(), 16.0);
        other_world.add_room(Room::new(
            &mut editor.game.ecs,
            other_room_id,
            other_world.grid_size,
        ));
        editor.game.add_world(other_world);
        let original_position = Vec2::new(160.0, 224.0);
        let entity_id = editor
            .game
            .ecs
            .create_entity()
            .with(Transform {
                position: original_position,
                ..Default::default()
            })
            .with_current_room(other_room_id)
            .finish();
        (other_world_id, other_room_id, entity_id, original_position)
    });

    push_command(Box::new(DeleteRoomsCmd::new(world_id, vec![room_id])));
    apply_pending_commands();

    with_editor(|editor| {
        assert!(test_value(editor.game.get_world(other_world_id))
            .get_room(other_room_id)
            .is_some());
        assert_eq!(
            editor
                .game
                .ecs
                .get::<Transform>(entity_id)
                .map(|transform| transform.position),
            Some(original_position)
        );
        assert_eq!(
            editor
                .game
                .ecs
                .get::<CurrentRoom>(entity_id)
                .map(|current_room| current_room.room_id),
            Some(other_room_id)
        );
    });
}

#[test]
fn execute_undo_redo_room_rename_changes_only_the_room_name() {
    let _context = setup_editor("world-editor-rename-room-command");
    enter_room_mode();
    let (world_id, original_room) = with_editor(|editor| {
        let world_id = test_value(editor.game.current_world_id);
        let room = test_value(editor.game.current_world().rooms().first());
        (world_id, room.clone())
    });
    let room_id = original_room.id;
    let original_name = original_room.name.clone();
    let renamed = format!("{original_name} renamed");

    push_command(Box::new(RenameRoomCmd::new(
        world_id,
        room_id,
        renamed.clone(),
    )));
    apply_pending_commands();

    with_editor(|editor| {
        let room = test_value(
            editor
                .game
                .get_world(world_id)
                .and_then(|world| world.get_room(room_id)),
        );
        assert_eq!(room.name, renamed);
        assert_room_matches_except_name(room, &original_room);
    });

    request_undo();
    apply_pending_commands();

    with_editor(|editor| {
        let room = test_value(
            editor
                .game
                .get_world(world_id)
                .and_then(|world| world.get_room(room_id)),
        );
        assert_eq!(room.name, original_name);
        assert_room_matches_except_name(room, &original_room);
    });

    request_redo();
    apply_pending_commands();

    with_editor(|editor| {
        let room = test_value(
            editor
                .game
                .get_world(world_id)
                .and_then(|world| world.get_room(room_id)),
        );
        assert_eq!(room.name, renamed);
        assert_room_matches_except_name(room, &original_room);
    });
}

fn assert_room_matches_except_name(actual: &Room, expected: &Room) {
    assert_eq!(actual.id, expected.id);
    assert_eq!(actual.position, expected.position);
    assert_eq!(actual.size, expected.size);
    assert_eq!(actual.exits, expected.exits);
    assert_eq!(actual.adjacent_rooms, expected.adjacent_rooms);
    assert_eq!(actual.tags, expected.tags);
    assert_eq!(actual.variants.len(), expected.variants.len());
    assert_eq!(actual.darkness, expected.darkness);
    assert_eq!(actual.ambient_color, expected.ambient_color);
    assert_eq!(actual.exposure, expected.exposure);
    assert_eq!(actual.singleton, expected.singleton);
}

fn capture_entities(ecs: &mut Ecs, entities: &HashSet<Entity>) -> Vec<EntitySnapshot> {
    let mut entities: Vec<Entity> = entities.iter().copied().collect();
    entities.sort_unstable();
    entities
        .into_iter()
        .map(|entity| EntitySnapshot {
            entity,
            components: capture_entity(ecs, entity),
        })
        .collect()
}

fn test_value<T>(value: Option<T>) -> T {
    match value {
        Some(value) => value,
        None => panic!("test fixture value should be present"),
    }
}
