use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::room::room_lifecycle_utils::applies_in_world;
use crate::editor_global::with_editor;
use engine_core::worlds::{RoomId, WorldId};

#[derive(Debug)]
pub struct RenameRoomCmd {
    world_id: WorldId,
    room_id: RoomId,
    new_name: String,
    old_name: Option<String>,
}

impl RenameRoomCmd {
    pub fn new(world_id: WorldId, room_id: RoomId, new_name: String) -> Self {
        Self {
            world_id,
            room_id,
            new_name,
            old_name: None,
        }
    }
}

impl EditorCommand for RenameRoomCmd {
    fn execute(&mut self) {
        with_editor(|editor| {
            let Some(room) = editor
                .game
                .get_world_mut(self.world_id)
                .and_then(|world| world.get_room_mut(self.room_id))
            else {
                return;
            };
            if self.old_name.is_none() {
                self.old_name = Some(room.name.clone());
            }
            room.name.clone_from(&self.new_name);
        });
    }

    fn undo(&mut self) {
        let Some(old_name) = self.old_name.as_ref() else {
            return;
        };
        with_editor(|editor| {
            let Some(room) = editor
                .game
                .get_world_mut(self.world_id)
                .and_then(|world| world.get_room_mut(self.room_id))
            else {
                return;
            };
            room.name.clone_from(old_name);
        });
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        applies_in_world(self.world_id, current_mode)
    }
}
