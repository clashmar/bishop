use super::TileSetSnapshot;
use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::with_editor;
use engine_core::ecs::{Entity, Ecs, GroupSnapshot, capture_subtree, restore_subtree};
use engine_core::tiles::TileSetId;
use std::collections::HashSet;

#[derive(Debug)]
struct DeletedTileSetState {
    registry_snapshot: TileSetSnapshot,
    placement_roots: Vec<Entity>,
    placements: GroupSnapshot,
}

/// Undo-able command for deleting a tile set and all of its placements.
#[derive(Debug)]
pub struct DeleteTileSetCmd {
    set_id: TileSetId,
    saved: Option<DeletedTileSetState>,
}

impl DeleteTileSetCmd {
    pub fn new(set_id: TileSetId) -> Self {
        Self { set_id, saved: None }
    }
}

impl EditorCommand for DeleteTileSetCmd {
    fn execute(&mut self) {
        with_editor(|editor| {
            if self.saved.is_none() {
                let Some(set) = editor.game.tile_registry.get_set(self.set_id).cloned() else {
                    return;
                };

                let mut seen = HashSet::new();
                let mut placement_roots = Vec::new();
                for tile_id in &set.tile_ids {
                    for &entity in editor.game.ecs.tile_entities_for_definition(*tile_id) {
                        if seen.insert(entity) {
                            placement_roots.push(entity);
                        }
                    }
                }

                let mut placements = GroupSnapshot::new();
                {
                    let ctx = &mut editor.game.ctx_mut();
                    for &entity in &placement_roots {
                        placements.extend(capture_subtree(ctx.ecs, entity));
                    }
                    for &entity in &placement_roots {
                        Ecs::remove_entity(ctx, entity);
                    }
                }

                let Some(registry_snapshot) = editor.game.tile_registry.remove_set(self.set_id) else {
                    return;
                };
                self.saved = Some(DeletedTileSetState {
                    registry_snapshot,
                    placement_roots,
                    placements,
                });
            } else if let Some(saved) = &self.saved {
                {
                    let ctx = &mut editor.game.ctx_mut();
                    for &entity in &saved.placement_roots {
                        Ecs::remove_entity(ctx, entity);
                    }
                }
                editor.game.tile_registry.remove_set(self.set_id);
            }

            editor.room_editor.clear_selection();
        });
    }

    fn undo(&mut self) {
        with_editor(|editor| {
            let Some(saved) = &self.saved else {
                return;
            };
            let (set, definitions) = saved.registry_snapshot.clone();
            editor.game.tile_registry.restore_set(set, definitions);
            {
                let ctx = &mut editor.game.ctx_mut();
                restore_subtree(ctx, &saved.placements);
            }
            for &entity in &saved.placement_roots {
                editor.room_editor.add_to_selection(entity);
            }
        });
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        matches!(current_mode, EditorMode::Room(_))
    }
}
