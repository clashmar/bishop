use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::room::room_lifecycle_utils::{
    applies_in_world, capture_room_entities, RoomEntityState,
};
use crate::editor_global::with_editor;
use crate::world::rebuild_room_adjacency;
use crate::world::world_editor::WorldEditor;
use bishop::prelude::Vec2;
use engine_core::ecs::{restore_subtree, Ecs};
use engine_core::worlds::{Room, RoomId, WorldId};

#[derive(Debug)]
pub struct CreateRoomCmd {
    world_id: WorldId,
    name: String,
    position: Vec2,
    size: Vec2,
    room_id: Option<RoomId>,
    room_to_restore: Option<Room>,
    entity_state: Option<RoomEntityState>,
}

impl CreateRoomCmd {
    pub fn new(world_id: WorldId, name: String, position: Vec2, size: Vec2) -> Self {
        Self {
            world_id,
            name,
            position,
            size,
            room_id: None,
            room_to_restore: None,
            entity_state: None,
        }
    }
}

impl EditorCommand for CreateRoomCmd {
    fn execute(&mut self) {
        if self.room_to_restore.is_some() {
            let Some(room_id) = self.room_id else {
                return;
            };
            let can_restore = with_editor(|editor| {
                editor.game.current_world_id == Some(self.world_id)
                    && editor
                        .game
                        .get_world(self.world_id)
                        .is_some_and(|world| world.get_room(room_id).is_none())
            });
            if !can_restore {
                return;
            }
            let Some(room) = self.room_to_restore.take() else {
                return;
            };
            let Some(entity_state) = self.entity_state.as_ref() else {
                self.room_to_restore = Some(room);
                return;
            };
            with_editor(|editor| {
                let Some(world) = editor.game.get_world_mut(self.world_id) else {
                    self.room_to_restore = Some(room);
                    return;
                };
                world.add_room(room);
                rebuild_room_adjacency(world);
                world.rebuild_room_grid();

                let mut ctx = editor.game.ctx_mut();
                restore_subtree(&mut ctx, &entity_state.components);
            });
            return;
        }

        let captured = with_editor(|editor| {
            if editor.game.current_world_id != Some(self.world_id) {
                return None;
            }
            let room_id = WorldEditor::new().create_new_room(
                &mut editor.game,
                &self.name,
                self.position,
                self.size,
            );
            let singleton = editor
                .game
                .get_world(self.world_id)
                .and_then(|world| world.get_room(room_id))
                .map(|room| room.singleton)?;
            let entity_state = capture_room_entities(
                &mut editor.game.ecs,
                room_id,
                singleton,
            );
            Some((room_id, entity_state))
        });
        if let Some((room_id, entity_state)) = captured {
            self.room_id = Some(room_id);
            self.entity_state = Some(entity_state);
        }
    }

    fn undo(&mut self) {
        let (Some(room_id), Some(entity_state)) = (self.room_id, self.entity_state.as_ref()) else {
            return;
        };
        with_editor(|editor| {
            if editor.game.current_world_id != Some(self.world_id) {
                return;
            }
            let mut ctx = editor.game.ctx_mut();
            if !ctx
                .world
                .as_deref()
                .is_some_and(|world| world.id == self.world_id)
            {
                return;
            }
            for &entity in &entity_state.entities {
                Ecs::remove_entity(&mut ctx, entity);
            }
            let Some(world) = ctx.world.as_deref_mut() else {
                return;
            };
            self.room_to_restore = world.remove_room(room_id);
            rebuild_room_adjacency(world);
            world.rebuild_room_grid();
        });
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        applies_in_world(self.world_id, current_mode)
    }
}
