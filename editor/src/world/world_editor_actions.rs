use crate::commands::room::{CreateRoomCmd, DeleteRoomsCmd, MoveRoomsCmd};
use crate::editor_global::{push_command, push_toast};
use crate::world::coord::round_to_grid;
use crate::world::world_editor::WorldEditor;
use bishop::prelude::*;
use engine_core::constants::lighting;
use engine_core::game::{Game, GameCtxMut};
use engine_core::tiles::TileMap;
use engine_core::worlds::*;

pub(super) fn snap_room_move_delta(delta: Vec2, grid_size: f32) -> Vec2 {
    Vec2::new(
        round_to_grid(delta.x, grid_size),
        round_to_grid(delta.y, grid_size),
    )
}

impl WorldEditor {
    /// Deletes the selected rooms as one undoable action.
    pub fn delete_rooms(&mut self, ctx: &mut GameCtxMut, room_ids: Vec<RoomId>) {
        if room_ids.is_empty() {
            return;
        }
        let Some(world_id) = ctx.world.as_deref().map(|world| world.id) else {
            return;
        };
        push_command(Box::new(DeleteRoomsCmd::new(world_id, room_ids)));
    }

    /// Moves selected rooms by a grid-snapped world-space delta.
    pub fn move_rooms(&mut self, game: &mut Game, room_ids: Vec<RoomId>, delta: Vec2) {
        let Some(world_id) = game.current_world_id else {
            return;
        };
        let Some(world) = game.get_world(world_id) else {
            return;
        };
        let grid_size = world.grid_size;
        if grid_size <= 0.0 {
            return;
        }
        let delta = snap_room_move_delta(delta, grid_size);
        if !MoveRoomsCmd::can_move(world, &room_ids, delta) {
            return;
        }
        push_command(Box::new(MoveRoomsCmd::new(world_id, room_ids, delta)));
    }

    /// Helper used by the UI when the user finishes a drag-to-place.
    /// Places a room in the current world.
    pub fn place_room_from_drag(
        &mut self,
        game: &mut Game,
        top_left: Vec2,
        size: Vec2,
        grid_size: f32,
    ) {
        let Some(world_id) = game.current_world_id else {
            return;
        };
        let origin_in_pixels = top_left * grid_size;
        push_command(Box::new(CreateRoomCmd::new(
            world_id,
            "untitled".to_owned(),
            origin_in_pixels,
            size,
        )));
    }

    /// Create a new room in the current world and return its id.
    pub(crate) fn create_new_room(
        &mut self,
        game: &mut Game,
        name: &str,
        position: Vec2,
        size: Vec2,
    ) -> RoomId {
        let tilemap = TileMap::new(size.x as usize, size.y as usize);

        let variant = RoomVariant {
            id: "default".to_string(),
            tilemap,
            ..Default::default()
        };

        let id = game.id_allocator.allocate_room_id();
        let grid_size = game.current_world().grid_size;

        let room = Room {
            id,
            name: name.to_string(),
            position,
            size,
            exits: vec![],
            adjacent_rooms: vec![],
            tags: vec![],
            variants: vec![variant],
            darkness: lighting::DEFAULT_ROOM_DARKNESS,
            ambient_color: lighting::DEFAULT_ROOM_AMBIENT_COLOR,
            exposure: lighting::DEFAULT_ROOM_EXPOSURE,
            directional_light: RoomDirectionalLight::default(),
            singleton: Room::create_room_singleton_entity(&mut game.ecs, id),
        };

        Room::create_camera_entity(&mut game.ecs, room.id, room.position, grid_size);

        let cur_world = game
            .current_world_mut()
            .expect("add_room requires a current world");

        cur_world.add_room(room);

        rebuild_room_adjacency(cur_world);
        cur_world.rebuild_room_grid();

        id
    }

    fn are_rooms_adjacent(a: &Room, b: &Room) -> bool {
        let a_rect = Rect::new(a.position.x, a.position.y, a.size.x, a.size.y);
        let b_rect = Rect::new(b.position.x, b.position.y, b.size.x, b.size.y);

        let horizontal_touch = a_rect.x < b_rect.x + b_rect.w
            && a_rect.x + a_rect.w > b_rect.x
            && (a_rect.y + a_rect.h == b_rect.y || b_rect.y + b_rect.h == a_rect.y);

        let vertical_touch = a_rect.y < b_rect.y + b_rect.h
            && a_rect.y + a_rect.h > b_rect.y
            && (a_rect.x + a_rect.w == b_rect.x || b_rect.x + b_rect.w == a_rect.x);

        horizontal_touch || vertical_touch
    }
}

/// Rebuilds adjacency links between rooms in a world.
pub(crate) fn rebuild_room_adjacency(world: &mut World) {
    let room_adjacencies: Vec<Vec<RoomId>> = (0..world.rooms().len())
        .map(|room_index| {
            let room = &world.rooms()[room_index];
            world
                .rooms()
                .iter()
                .filter(|other| other.id != room.id && WorldEditor::are_rooms_adjacent(room, other))
                .map(|other| other.id)
                .collect()
        })
        .collect();

    for (room, adjacent_rooms) in world.rooms_mut().iter_mut().zip(room_adjacencies) {
        room.adjacent_rooms = adjacent_rooms;
    }
}

/// Returns a unique world name and reports when it was adjusted.
pub(crate) fn resolve_world_name(game: &Game, world_id: WorldId, desired: &str) -> String {
    let unique = game.unique_world_name(desired, Some(world_id));
    if unique != desired {
        push_toast(
            format!("'{}' is already taken, renamed to '{}'", desired, unique),
            3.0,
        );
    }
    unique
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::EditorMode;
    use crate::editor_global::{
        apply_pending_commands, request_redo, request_undo, with_editor,
    };
    use crate::test_utils::setup_editor;
    use engine_core::ecs::{CurrentRoom, Singleton};

    #[test]
    fn room_move_delta_when_snapped_rounds_each_axis_to_active_grid() {
        assert_eq!(
            snap_room_move_delta(Vec2::new(25.0, -9.0), 16.0),
            Vec2::new(32.0, -16.0)
        );
    }

    #[test]
    fn create_new_room_when_called_assigns_room_singleton() {
        let mut game = Game::default();
        game.add_world(World::new(WorldId(1), "test".to_string(), 16.0));
        let mut editor = WorldEditor::new();

        let room_id = editor.create_new_room(
            &mut game,
            "Room",
            Vec2::new(32.0, 48.0),
            Vec2::new(4.0, 3.0),
        );

        let Some(room) = game.current_world().get_room(room_id) else {
            panic!("created room should exist");
        };
        let singleton = room.singleton;

        assert!(game.ecs.has::<Singleton>(singleton));
        assert_eq!(
            game.ecs.get::<CurrentRoom>(singleton).map(|current| current.room_id),
            Some(room_id)
        );
    }

    #[test]
    fn place_room_from_drag_when_called_queues_undoable_command() {
        let _context = setup_editor("world-editor-create-room-action");
        let (world_id, grid_size) = with_editor(|editor| {
            let Some(world_id) = editor.game.current_world_id else {
                panic!("test editor should have a current world");
            };
            editor.mode = EditorMode::World(world_id);
            editor.cur_world_id = Some(world_id);
            (world_id, editor.game.current_world().grid_size)
        });
        let top_left = Vec2::new(512.0, 512.0);
        let size = Vec2::new(4.0, 3.0);
        let position = top_left * grid_size;

        with_editor(|editor| {
            WorldEditor::new().place_room_from_drag(
                &mut editor.game,
                top_left,
                size,
                grid_size,
            );
        });
        apply_pending_commands();

        let room_id = with_editor(|editor| {
            editor
                .game
                .get_world(world_id)
                .and_then(|world| world.room_at(position + Vec2::ONE))
        });
        assert!(room_id.is_some());

        request_undo();
        apply_pending_commands();
        assert_eq!(
            with_editor(|editor| editor
                .game
                .get_world(world_id)
                .and_then(|world| world.room_at(position + Vec2::ONE))),
            None
        );

        request_redo();
        apply_pending_commands();
        assert_eq!(
            with_editor(|editor| editor
                .game
                .get_world(world_id)
                .and_then(|world| world.room_at(position + Vec2::ONE))),
            room_id
        );
    }

    #[test]
    fn delete_rooms_when_called_queues_one_undoable_command_for_selection() {
        let _context = setup_editor("world-editor-delete-selected-rooms-action");
        let room_ids = with_editor(|editor| {
            let first = WorldEditor::new().create_new_room(
                &mut editor.game,
                "First",
                Vec2::new(32.0, 48.0),
                Vec2::new(4.0, 3.0),
            );
            let second = WorldEditor::new().create_new_room(
                &mut editor.game,
                "Second",
                Vec2::new(160.0, 48.0),
                Vec2::new(4.0, 3.0),
            );
            (first, second)
        });

        with_editor(|editor| {
            let mut ctx = editor.game.ctx_mut();
            WorldEditor::new().delete_rooms(&mut ctx, vec![room_ids.0, room_ids.1]);
        });
        apply_pending_commands();

        with_editor(|editor| {
            let world = editor.game.current_world();
            assert!(world.get_room(room_ids.0).is_none());
            assert!(world.get_room(room_ids.1).is_none());
        });
    }

    #[test]
    fn delete_rooms_when_called_queues_undoable_command_for_one_room() {
        let _context = setup_editor("world-editor-delete-room-action");
        let (room_id, singleton) = with_editor(|editor| {
            let room_id = WorldEditor::new().create_new_room(
                &mut editor.game,
                "Room",
                Vec2::new(32.0, 48.0),
                Vec2::new(4.0, 3.0),
            );
            let Some(room) = editor.game.current_world().get_room(room_id) else {
                panic!("created room should exist");
            };
            (room_id, room.singleton)
        });

        with_editor(|editor| {
            let mut ctx = editor.game.ctx_mut();
            WorldEditor::new().delete_rooms(&mut ctx, vec![room_id]);
        });
        apply_pending_commands();

        with_editor(|editor| {
            assert!(editor.game.current_world().get_room(room_id).is_none());
            assert!(!editor.game.ecs.has::<Singleton>(singleton));
        });
    }
}
