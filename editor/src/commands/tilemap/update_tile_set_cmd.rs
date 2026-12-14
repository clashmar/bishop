use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::with_editor;
use engine_core::tiles::{TileDef, TileDefId, TileSetId};

/// Undo-able command for renaming a tile set and updating its entry data.
#[derive(Debug)]
pub struct UpdateTileSetCmd {
    set_id: TileSetId,
    before_name: String,
    after_name: String,
    definition_updates: Vec<(TileDefId, TileDef, TileDef)>,
}

impl UpdateTileSetCmd {
    pub fn new(
        set_id: TileSetId,
        before_name: String,
        after_name: String,
        definition_updates: Vec<(TileDefId, TileDef, TileDef)>,
    ) -> Self {
        Self {
            set_id,
            before_name,
            after_name,
            definition_updates,
        }
    }

    fn apply(&self, use_after_values: bool) {
        with_editor(|editor| {
            let name = if use_after_values {
                self.after_name.clone()
            } else {
                self.before_name.clone()
            };
            editor.game.tile_registry.rename_set(self.set_id, name);

            for (tile_id, before, after) in &self.definition_updates {
                let belongs_to_set = editor
                    .game
                    .tile_registry
                    .set_for_definition(*tile_id)
                    .is_some_and(|set| set.id == self.set_id);
                if !belongs_to_set {
                    continue;
                }

                let definition = if use_after_values { after } else { before };
                editor.game.tile_registry.replace(*tile_id, definition.clone());
                editor.game.sync_tile_definition(*tile_id);
            }
        });
    }
}

impl EditorCommand for UpdateTileSetCmd {
    fn execute(&mut self) {
        self.apply(true);
    }

    fn undo(&mut self) {
        self.apply(false);
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        matches!(current_mode, EditorMode::Room(_))
    }
}
