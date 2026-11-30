use super::TileSetSnapshot;
use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::with_editor;
use engine_core::ecs::SpriteId;
use engine_core::tiles::{TileGrid, TileSetId};

/// Undo-able command for creating a tile set from a source grid.
#[derive(Debug)]
pub struct CreateTileSetCmd {
    name: String,
    sprite_id: SpriteId,
    grid: TileGrid,
    source_width: u32,
    source_height: u32,
    set_id: Option<TileSetId>,
    removed_set: Option<TileSetSnapshot>,
}

impl CreateTileSetCmd {
    pub fn new(
        name: String,
        sprite_id: SpriteId,
        grid: TileGrid,
        source_width: u32,
        source_height: u32,
    ) -> Self {
        Self {
            name,
            sprite_id,
            grid,
            source_width,
            source_height,
            set_id: None,
            removed_set: None,
        }
    }
}

impl EditorCommand for CreateTileSetCmd {
    fn execute(&mut self) {
        with_editor(|editor| {
            if let Some((set, definitions)) = self.removed_set.take() {
                self.set_id = Some(set.id);
                editor.game.tile_registry.restore_set(set, definitions);
                return;
            }

            if self.set_id.is_none() {
                self.set_id = editor
                    .game
                    .tile_registry
                    .create_grid_set(
                        self.name.clone(),
                        self.sprite_id,
                        self.grid,
                        self.source_width,
                        self.source_height,
                    )
                    .ok();
            }
        });
    }

    fn undo(&mut self) {
        with_editor(|editor| {
            if let Some(set_id) = self.set_id {
                self.removed_set = editor.game.tile_registry.remove_set(set_id);
            }
        });
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        matches!(current_mode, EditorMode::Room(_))
    }
}
