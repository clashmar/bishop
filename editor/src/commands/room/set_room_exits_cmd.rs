use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::with_editor;
use engine_core::worlds::{Exit, RoomId};

/// An undoable replacement of a room's exit list.
#[derive(Debug)]
pub struct SetRoomExitsCmd {
    room_id: RoomId,
    after: Vec<Exit>,
    before: Option<Vec<Exit>>,
    state_captured: bool,
}

impl SetRoomExitsCmd {
    /// Creates a command that replaces the exits belonging to one room.
    pub fn new(room_id: RoomId, after: Vec<Exit>) -> Self {
        Self {
            room_id,
            after,
            before: None,
            state_captured: false,
        }
    }

    fn capture_before(&mut self) {
        if self.state_captured {
            return;
        }

        with_editor(|editor| {
            self.before = editor
                .game
                .current_world()
                .get_room(self.room_id)
                .map(|room| room.exits.clone());
        });
        self.state_captured = true;
    }

    fn apply(&self, exits: &[Exit]) {
        with_editor(|editor| {
            if let Some(room) = editor
                .game
                .current_world_mut()
                .and_then(|world| world.get_room_mut(self.room_id))
            {
                room.exits = exits.to_vec();
            }
        });
    }
}

impl EditorCommand for SetRoomExitsCmd {
    fn execute(&mut self) {
        self.capture_before();
        self.apply(&self.after);
    }

    fn undo(&mut self) {
        if let Some(before) = &self.before {
            self.apply(before);
        }
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        current_mode == EditorMode::Room(self.room_id)
    }
}
