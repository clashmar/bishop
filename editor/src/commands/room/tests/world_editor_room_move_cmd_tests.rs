use super::{
    apply_pending_commands, push_command, request_redo, request_undo, setup_editor, with_editor,
};
use crate::app::EditorMode;
use crate::commands::room::MoveRoomsCmd;
use crate::editor_global::with_command_manager;
use crate::world::world_editor::WorldEditor;
use bishop::prelude::Vec2;
use engine_core::ecs::{CurrentRoom, Ecs, Entity, TilePlacement, Transform};
use engine_core::tiles::TileDefId;
use engine_core::worlds::{
    BackRoomLayer, InteriorZone, InteriorZoneBounds, InteriorZoneId, Room, RoomId, RoomLayers,
    RoomVariant, WorldId,
};
use std::collections::HashMap;

struct MoveFixture {
    world_id: WorldId,
    first_room_id: RoomId,
    second_room_id: RoomId,
    first_room_position: Vec2,
    second_room_position: Vec2,
    room_size: Vec2,
    second_entity_position: Vec2,
    grid_size: f32,
    first_entity: Entity,
    second_entity: Entity,
    tile_entity: Entity,
}

#[test]
fn execute_undo_redo_room_move_translates_room_entities_and_preserves_local_tiles() {
    let _context = setup_editor("world-editor-move-room-command");
    let fixture = prepare_two_rooms();
    let delta = Vec2::new(32.0, 16.0);
    let original_entity_positions = with_editor(|editor| {
        room_entity_positions(&editor.game.ecs, fixture.first_room_id)
    });
    let original_tile = with_editor(|editor| {
        editor.game.ecs.get::<TilePlacement>(fixture.tile_entity).copied()
    });

    push_command(Box::new(MoveRoomsCmd::new(
        fixture.world_id,
        vec![fixture.first_room_id],
        delta,
    )));
    apply_pending_commands();

    let expected_position = fixture.first_room_position + delta;
    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            expected_position
        );
        assert_eq!(world.room_at(expected_position + Vec2::ONE), Some(fixture.first_room_id));
        assert_eq!(world.room_at(fixture.first_room_position + Vec2::ONE), None);
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            translate_positions(original_entity_positions.clone(), delta)
        );
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(fixture.tile_entity).copied(),
            original_tile
        );
        assert_eq!(
            editor
                .game
                .ecs
                .get::<CurrentRoom>(fixture.first_entity)
                .map(|current_room| current_room.room_id),
            Some(fixture.first_room_id)
        );
        assert_eq!(
            editor.game.ecs.get::<Transform>(fixture.second_entity).map(|transform| transform.position),
            Some(fixture.second_entity_position)
        );
    });

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            fixture.first_room_position
        );
        assert_eq!(world.room_at(fixture.first_room_position + Vec2::ONE), Some(fixture.first_room_id));
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            original_entity_positions
        );
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(fixture.tile_entity).copied(),
            original_tile
        );
    });

    request_redo();
    apply_pending_commands();
    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            expected_position
        );
        assert_eq!(world.room_at(expected_position + Vec2::ONE), Some(fixture.first_room_id));
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(fixture.tile_entity).copied(),
            original_tile
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            translate_positions(original_entity_positions, delta)
        );
    });
}

#[test]
fn execute_undo_redo_room_move_translates_interior_zones_in_every_variant() {
    let _context = setup_editor("world-editor-move-room-interior-zones");
    let fixture = prepare_two_rooms();
    let delta = Vec2::new(32.0, 16.0);
    let original_zones = with_editor(|editor| {
        let room = editor
            .game
            .get_world_mut(fixture.world_id)
            .and_then(|world| world.get_room_mut(fixture.first_room_id))
            .unwrap_or_else(|| panic!("test room should exist"));
        room.variants[0].layers.back = Some(BackRoomLayer {
            interior_zones: vec![
                InteriorZone {
                    id: InteriorZoneId(1),
                    bounds: InteriorZoneBounds::new(32, 32, 16, 16),
                },
                InteriorZone {
                    id: InteriorZoneId(2),
                    bounds: InteriorZoneBounds::new(48, 32, 16, 16),
                },
            ],
            ..Default::default()
        });
        room.variants.push(RoomVariant {
            id: "alternate".to_owned(),
            layers: RoomLayers {
                back: Some(BackRoomLayer {
                    interior_zones: vec![InteriorZone {
                        id: InteriorZoneId(3),
                        bounds: InteriorZoneBounds::new(64, 48, 16, 16),
                    }],
                    ..Default::default()
                }),
            },
            ..RoomVariant::default()
        });
        interior_zones_by_variant(room)
    });
    let expected_zones = vec![
        vec![
            InteriorZone {
                id: InteriorZoneId(1),
                bounds: InteriorZoneBounds::new(64, 48, 16, 16),
            },
            InteriorZone {
                id: InteriorZoneId(2),
                bounds: InteriorZoneBounds::new(80, 48, 16, 16),
            },
        ],
        vec![InteriorZone {
            id: InteriorZoneId(3),
            bounds: InteriorZoneBounds::new(96, 64, 16, 16),
        }],
    ];

    push_command(Box::new(MoveRoomsCmd::new(
        fixture.world_id,
        vec![fixture.first_room_id],
        delta,
    )));
    apply_pending_commands();

    with_editor(|editor| {
        let room = test_value(
            editor
                .game
                .get_world(fixture.world_id)
                .and_then(|world| world.get_room(fixture.first_room_id)),
        );
        assert_eq!(interior_zones_by_variant(room), expected_zones);
    });

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        let room = test_value(
            editor
                .game
                .get_world(fixture.world_id)
                .and_then(|world| world.get_room(fixture.first_room_id)),
        );
        assert_eq!(interior_zones_by_variant(room), original_zones);
    });

    request_redo();
    apply_pending_commands();
    with_editor(|editor| {
        let room = test_value(
            editor
                .game
                .get_world(fixture.world_id)
                .and_then(|world| world.get_room(fixture.first_room_id)),
        );
        assert_eq!(interior_zones_by_variant(room), expected_zones);
    });
}

#[test]
fn execute_undo_redo_room_group_move_preserves_relative_offsets() {
    let _context = setup_editor("world-editor-move-room-group-command");
    let fixture = prepare_two_rooms();
    let delta = Vec2::new(16.0, -16.0);
    let original_first_positions = with_editor(|editor| {
        room_entity_positions(&editor.game.ecs, fixture.first_room_id)
    });
    let original_second_positions = with_editor(|editor| {
        room_entity_positions(&editor.game.ecs, fixture.second_room_id)
    });

    push_command(Box::new(MoveRoomsCmd::new(
        fixture.world_id,
        vec![fixture.first_room_id, fixture.second_room_id],
        delta,
    )));
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        let first = test_value(world.get_room(fixture.first_room_id));
        let second = test_value(world.get_room(fixture.second_room_id));
        assert_eq!(first.position, fixture.first_room_position + delta);
        assert_eq!(second.position, fixture.second_room_position + delta);
        assert_eq!(first.size, fixture.room_size);
        assert_eq!(second.size, fixture.room_size);
        assert_eq!(second.position - first.position, fixture.second_room_position - fixture.first_room_position);
        assert_eq!(world.room_at(first.position + Vec2::ONE), Some(fixture.first_room_id));
        assert_eq!(world.room_at(second.position + Vec2::ONE), Some(fixture.second_room_id));
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            translate_positions(original_first_positions.clone(), delta)
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.second_room_id),
            translate_positions(original_second_positions.clone(), delta)
        );
    });

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            fixture.first_room_position
        );
        assert_eq!(
            test_value(world.get_room(fixture.second_room_id)).position,
            fixture.second_room_position
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            original_first_positions
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.second_room_id),
            original_second_positions
        );
    });

    request_redo();
    apply_pending_commands();
    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            fixture.first_room_position + delta
        );
        assert_eq!(
            test_value(world.get_room(fixture.second_room_id)).position,
            fixture.second_room_position + delta
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            translate_positions(original_first_positions, delta)
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.second_room_id),
            translate_positions(original_second_positions, delta)
        );
    });
}

#[test]
fn move_rooms_when_delta_is_not_grid_aligned_snaps_to_grid() {
    let _context = setup_editor("world-editor-move-room-grid-snap");
    let fixture = prepare_two_rooms();

    with_editor(|editor| {
        WorldEditor::new().move_rooms(
            &mut editor.game,
            vec![fixture.first_room_id],
            Vec2::new(17.0, -7.0),
        );
    });
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            fixture.first_room_position + Vec2::new(fixture.grid_size, 0.0)
        );
        assert_eq!(with_command_manager(|manager| manager.undo_stack_len()), 1);
    });
}

#[test]
fn move_rooms_when_group_would_overlap_an_unselected_room_rejects_without_history() {
    let _context = setup_editor("world-editor-move-room-overlap");
    let fixture = prepare_two_rooms();
    let original_entity_positions = with_editor(|editor| {
        room_entity_positions(&editor.game.ecs, fixture.first_room_id)
    });

    with_editor(|editor| {
        WorldEditor::new().move_rooms(
            &mut editor.game,
            vec![fixture.first_room_id],
            Vec2::new(112.0, 0.0),
        );
    });
    apply_pending_commands();

    with_editor(|editor| {
        let world = test_value(editor.game.get_world(fixture.world_id));
        assert_eq!(
            test_value(world.get_room(fixture.first_room_id)).position,
            fixture.first_room_position
        );
        assert_eq!(
            test_value(world.get_room(fixture.second_room_id)).position,
            fixture.second_room_position
        );
        assert_eq!(
            room_entity_positions(&editor.game.ecs, fixture.first_room_id),
            original_entity_positions
        );
        assert_eq!(with_command_manager(|manager| manager.undo_stack_len()), 0);
        assert_eq!(with_command_manager(|manager| manager.pending_len()), 0);
    });
}

fn prepare_two_rooms() -> MoveFixture {
    with_editor(|editor| {
        let Some(world_id) = editor.game.current_world_id else {
            panic!("test editor should have a current world");
        };
        editor.mode = EditorMode::World(world_id);
        editor.cur_world_id = Some(world_id);
        let Some(first_room_id) = editor
            .game
            .get_world(world_id)
            .and_then(|world| world.rooms().first())
            .map(|room| room.id)
        else {
            panic!("test editor should have an initial room");
        };
        let first_room_position = Vec2::new(32.0, 32.0);
        let second_room_position = Vec2::new(160.0, 32.0);
        let second_entity_position = Vec2::new(176.0, 64.0);
        let size = Vec2::new(4.0, 3.0);
        let grid_size = 16.0;
        let Some(world) = editor.game.get_world_mut(world_id) else {
            panic!("test editor should resolve its world");
        };
        world.grid_size = grid_size;
        let Some(first_room) = world.get_room_mut(first_room_id) else {
            panic!("test editor should resolve its initial room");
        };
        first_room.position = first_room_position;
        first_room.size = size;
        world.rebuild_room_grid();

        let second_room_id = WorldEditor::new().create_new_room(
            &mut editor.game,
            "Second room",
            second_room_position,
            size,
        );
        let first_entity = editor
            .game
            .ecs
            .create_entity()
            .with(Transform {
                position: Vec2::new(48.0, 64.0),
                ..Default::default()
            })
            .with_current_room(first_room_id)
            .finish();
        let second_entity = editor
            .game
            .ecs
            .create_entity()
            .with(Transform {
                position: second_entity_position,
                ..Default::default()
            })
            .with_current_room(second_room_id)
            .finish();
        let tile_entity = editor
            .game
            .ecs
            .create_entity()
            .with(TilePlacement::new(TileDefId(1), 1, 2))
            .with_current_room(first_room_id)
            .finish();
        MoveFixture {
            world_id,
            first_room_id,
            second_room_id,
            first_room_position,
            second_room_position,
            room_size: size,
            second_entity_position,
            grid_size,
            first_entity,
            second_entity,
            tile_entity,
        }
    })
}

fn interior_zones_by_variant(room: &Room) -> Vec<Vec<InteriorZone>> {
    room.variants
        .iter()
        .map(|variant| {
            variant
                .layers
                .back
                .as_ref()
                .map_or_else(Vec::new, |back| back.interior_zones.clone())
        })
        .collect()
}

fn room_entity_positions(ecs: &Ecs, room_id: RoomId) -> HashMap<Entity, Vec2> {
    ecs.entities_in_room(room_id)
        .iter()
        .filter_map(|&entity| {
            ecs.get::<Transform>(entity)
                .map(|transform| (entity, transform.position))
        })
        .collect()
}

fn translate_positions(mut positions: HashMap<Entity, Vec2>, delta: Vec2) -> HashMap<Entity, Vec2> {
    for position in positions.values_mut() {
        *position += delta;
    }
    positions
}

fn test_value<T>(value: Option<T>) -> T {
    match value {
        Some(value) => value,
        None => panic!("test fixture value should be present"),
    }
}
