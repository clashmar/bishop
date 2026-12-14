use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::with_editor;
use engine_core::ecs::{Ecs, TilePlacement};
use engine_core::tiles::apply_tile_placement_definition;
use engine_core::worlds::{RoomId, RoomLayer};

/// Describes the placement before and after an edit to one tilemap cell.
#[derive(Clone, Debug, PartialEq)]
pub struct TilePlacementChange {
    /// Grid coordinates of the changed cell.
    pub cell: (usize, usize),
    /// Placement before the edit, or `None` if the cell was empty.
    pub before: Option<TilePlacement>,
    /// Placement after the edit, or `None` if the cell is empty.
    pub after: Option<TilePlacement>,
}

/// An undoable set of tile placement changes for one room layer.
#[derive(Debug)]
pub struct SetTilePlacementsCmd {
    room_id: RoomId,
    layer: RoomLayer,
    changes: Vec<TilePlacementChange>,
}

impl SetTilePlacementsCmd {
    /// Creates a command to apply the specified cell changes to a room layer.
    pub fn new(room_id: RoomId, layer: RoomLayer, changes: Vec<TilePlacementChange>) -> Self {
        Self {
            room_id,
            layer,
            changes,
        }
    }

    fn apply(&self, after: bool) {
        with_editor(|editor| {
            for change in &self.changes {
                let placement = if after { change.after } else { change.before };
                let existing_entity = editor.game.ecs.tile_entity_at(
                    self.room_id,
                    self.layer,
                    change.cell.0,
                    change.cell.1,
                );

                let ctx = &mut editor.game.ctx_mut();
                if let Some(entity) = existing_entity {
                    Ecs::remove_entity(ctx, entity);
                }

                if let Some(placement) = placement {
                    let entity = ctx
                        .ecs
                        .create_entity()
                        .with(placement)
                        .with_current_room_layer(self.room_id, self.layer)
                        .finish();
                    apply_tile_placement_definition(ctx, entity);
                }
            }
        });
    }
}

impl EditorCommand for SetTilePlacementsCmd {
    fn execute(&mut self) {
        self.apply(true);
    }

    fn undo(&mut self) {
        self.apply(false);
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        current_mode == EditorMode::Room(self.room_id)
    }
}
