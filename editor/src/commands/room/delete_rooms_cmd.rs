use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::room::room_lifecycle_utils::{
    applies_in_world, capture_room_entities, RoomEntityState,
};
use crate::editor_global::with_editor;
use crate::world::rebuild_room_adjacency;
use engine_core::ecs::{restore_subtree, Ecs, Entity};
use engine_core::worlds::{Room, RoomId, WorldId};
use std::collections::HashMap;

#[derive(Debug)]
struct DeletedRoom {
    id: RoomId,
    room: Option<Room>,
    entity_state: RoomEntityState,
}

#[derive(Debug)]
pub struct DeleteRoomsCmd {
    world_id: WorldId,
    room_ids: Vec<RoomId>,
    original_order: Vec<RoomId>,
    deleted_rooms: Option<Vec<DeletedRoom>>,
}

impl DeleteRoomsCmd {
    pub fn new(world_id: WorldId, room_ids: Vec<RoomId>) -> Self {
        Self {
            world_id,
            room_ids,
            original_order: Vec::new(),
            deleted_rooms: None,
        }
    }
}

impl EditorCommand for DeleteRoomsCmd {
    fn execute(&mut self) {
        if let Some(deleted_rooms) = self.deleted_rooms.as_mut() {
            remove_saved_rooms(self.world_id, deleted_rooms);
            return;
        }

        let captured = with_editor(|editor| {
            if editor.game.current_world_id != Some(self.world_id) {
                return None;
            }
            let Some(world) = editor.game.get_world(self.world_id) else {
                return None;
            };
            let original_order: Vec<RoomId> = world.rooms().iter().map(|room| room.id).collect();
            let rooms: Vec<(RoomId, Entity)> = world
                .rooms()
                .iter()
                .filter(|room| self.room_ids.contains(&room.id))
                .map(|room| (room.id, room.singleton))
                .collect();
            if rooms.is_empty() {
                return None;
            }

            let deleted_rooms = rooms
                .into_iter()
                .map(|(room_id, singleton)| DeletedRoom {
                    id: room_id,
                    room: None,
                    entity_state: capture_room_entities(
                        &mut editor.game.ecs,
                        room_id,
                        singleton,
                    ),
                })
                .collect();
            Some((original_order, deleted_rooms))
        });
        let Some((original_order, deleted_rooms)) = captured else {
            return;
        };
        self.original_order = original_order;
        self.deleted_rooms = Some(deleted_rooms);
        if let Some(deleted_rooms) = self.deleted_rooms.as_mut() {
            remove_saved_rooms(self.world_id, deleted_rooms);
        }
    }

    fn undo(&mut self) {
        let Some(deleted_rooms) = self.deleted_rooms.as_mut() else {
            return;
        };
        let original_order = &self.original_order;
        with_editor(|editor| {
            if editor.game.current_world_id != Some(self.world_id) {
                return;
            }
            {
                let Some(world) = editor.game.get_world_mut(self.world_id) else {
                    return;
                };
                for deleted_room in deleted_rooms.iter_mut() {
                    if let Some(room) = deleted_room.room.take() {
                        world.add_room(room);
                    }
                }
                let order_indices: HashMap<RoomId, usize> = original_order
                    .iter()
                    .enumerate()
                    .map(|(index, room_id)| (*room_id, index))
                    .collect();
                world
                    .rooms_mut()
                    .sort_by_key(|room| order_indices.get(&room.id).copied().unwrap_or(usize::MAX));
                rebuild_room_adjacency(world);
                world.rebuild_room_grid();
            }
            let mut ctx = editor.game.ctx_mut();
            for deleted_room in deleted_rooms.iter() {
                restore_subtree(&mut ctx, &deleted_room.entity_state.components);
            }
        });
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        applies_in_world(self.world_id, current_mode)
    }
}

fn remove_saved_rooms(world_id: WorldId, deleted_rooms: &mut [DeletedRoom]) {
    with_editor(|editor| {
        if editor.game.current_world_id != Some(world_id) {
            return;
        }
        let mut ctx = editor.game.ctx_mut();
        if !ctx
            .world
            .as_deref()
            .is_some_and(|world| world.id == world_id)
        {
            return;
        }
        for deleted_room in deleted_rooms {
            if deleted_room.room.is_some() {
                continue;
            }
            if !ctx
                .world
                .as_deref()
                .is_some_and(|world| world.get_room(deleted_room.id).is_some())
            {
                continue;
            }
            for &entity in &deleted_room.entity_state.entities {
                Ecs::remove_entity(&mut ctx, entity);
            }
            let Some(world) = ctx.world.as_deref_mut() else {
                return;
            };
            if world.id != world_id {
                return;
            }
            deleted_room.room = world.remove_room(deleted_room.id);
        }
        if let Some(world) = ctx.world.as_deref_mut() {
            if world.id == world_id {
                rebuild_room_adjacency(world);
                world.rebuild_room_grid();
            }
        }
    });
}
