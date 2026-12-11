use super::TileSetSnapshot;
use super::aseprite_tileset_import_files::replace_file_atomically;
use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::editor_global::push_toast;
use crate::tilemap::aseprite_import::grid_sheet::{
    GridSheetExport, grid_cells_for_regions, validate_source_file,
};
use crate::tilemap::aseprite_import::refresh::{
    TileSetRefreshPreview, preview_source_refresh,
};
use crate::with_editor;
use engine_core::assets::{AssetKey, AssetRecord};
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::storage::resource_manifest::ResourceKey;
use engine_core::tiles::{
    GridCell, TileDefId, TileRegion, TileSetId, TileSetRefreshEntry, TileSetSource,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

/// Explicit resolution for a tile whose source identity cannot be inferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSetRefreshChoice {
    /// Remove the old tile definition from the refreshed set.
    Remove,
    /// Preserve the old ID and assign it to this new source cell.
    AssignTo(GridCell),
}

#[derive(Clone, Debug)]
struct RefreshState {
    before: TileSetSnapshot,
    after: TileSetSnapshot,
    sprite_key: AssetKey,
    sprite_record: AssetRecord,
    sprite_path: PathBuf,
    old_png: Vec<u8>,
    new_png: Vec<u8>,
}

struct RefreshInputs {
    source: TileSetSource,
    sprite_key: AssetKey,
    sprite_record: AssetRecord,
    sprite_path: PathBuf,
    old_png: Vec<u8>,
    old_regions: Vec<(TileDefId, TileRegion)>,
    placement_counts: BTreeMap<TileDefId, usize>,
}

/// Refreshes one imported tile set while preserving resolved tile identities.
#[derive(Debug)]
pub struct RefreshAsepriteTilesetCmd {
    set_id: TileSetId,
    exported_sheet: GridSheetExport,
    preview: TileSetRefreshPreview,
    choices: BTreeMap<TileDefId, TileSetRefreshChoice>,
    state: Option<RefreshState>,
    is_applied: bool,
}

impl RefreshAsepriteTilesetCmd {
    /// Creates a refresh command after all unresolved IDs have explicit choices.
    pub fn new(
        set_id: TileSetId,
        exported_sheet: GridSheetExport,
        preview: TileSetRefreshPreview,
        choices: BTreeMap<TileDefId, TileSetRefreshChoice>,
    ) -> Result<Self, String> {
        validate_choices(&preview, &exported_sheet, &choices)?;
        if preview.reconciliation.changed.is_empty()
            && preview.reconciliation.added.is_empty()
            && preview.reconciliation.removed.is_empty()
            && preview.reconciliation.ambiguous.is_empty()
        {
            return Err("Aseprite source has no tile-set changes to apply".to_string());
        }
        Ok(Self {
            set_id,
            exported_sheet,
            preview,
            choices,
            state: None,
            is_applied: false,
        })
    }

    fn apply_refresh(&self) -> Result<RefreshState, String> {
        let inputs = collect_refresh_inputs(self.set_id)?;
        let current_preview = preview_source_refresh(
            &inputs.source,
            &inputs.old_png,
            &inputs.old_regions,
            &self.exported_sheet,
            &inputs.placement_counts,
        )?;
        if current_preview != self.preview {
            return Err("Tile set changed after the refresh preview; preview it again".to_string());
        }
        let entries = refresh_entries(&self.preview, &self.exported_sheet, &self.choices)?;
        replace_file_atomically(
            &inputs.sprite_path,
            &inputs.old_png,
            &self.exported_sheet.png_bytes,
        )?;

        let update = with_editor(|editor| {
            let before = editor
                .game
                .tile_registry
                .replace_set_grid(
                    self.set_id,
                    self.exported_sheet.grid,
                    inputs.source.source_path.clone(),
                    entries,
                )
                .map_err(|_| "Tile set changed before refresh could be applied".to_string())?;
            let after = match tile_set_snapshot(editor, self.set_id) {
                Ok(after) => after,
                Err(error) => {
                    if let Some(current) = editor.game.tile_registry.remove_set(self.set_id) {
                        editor.game.tile_registry.restore_set(before.0.clone(), before.1.clone());
                        let _ = current;
                    }
                    return Err(error);
                }
            };
            Ok((before, after))
        });
        let (before, after) = match update {
            Ok(update) => update,
            Err(error) => {
                let rollback = replace_file_atomically(
                    &inputs.sprite_path,
                    &self.exported_sheet.png_bytes,
                    &inputs.old_png,
                );
                return match rollback {
                    Ok(()) => Err(error),
                    Err(rollback_error) => Err(format!(
                        "{error}; restoring the original tile-set sprite failed: {rollback_error}"
                    )),
                };
            }
        };
        with_editor(|editor| editor.save());
        Ok(RefreshState {
            before,
            after,
            sprite_key: inputs.sprite_key,
            sprite_record: inputs.sprite_record,
            sprite_path: inputs.sprite_path,
            old_png: inputs.old_png,
            new_png: self.exported_sheet.png_bytes.clone(),
        })
    }

    fn undo_refresh(state: &RefreshState, set_id: TileSetId) -> Result<(), String> {
        let current = with_editor(|editor| {
            if editor.game.asset_registry.record(state.sprite_key) != Some(&state.sprite_record) {
                return Err("Tile-set sprite registration changed after refresh".to_string());
            }
            tile_set_snapshot(editor, set_id)
        })?;
        if current != state.after {
            return Err("Tile set changed after refresh".to_string());
        }
        replace_file_atomically(&state.sprite_path, &state.new_png, &state.old_png)?;
        let result = with_editor(|editor| {
            let Some(current) = editor.game.tile_registry.remove_set(set_id) else {
                return Err("Refreshed tile set is no longer registered".to_string());
            };
            if current != state.after {
                editor.game.tile_registry.restore_set(current.0, current.1);
                return Err("Tile set changed while undoing refresh".to_string());
            }
            editor
                .game
                .tile_registry
                .restore_set(state.before.0.clone(), state.before.1.clone());
            Ok(())
        });
        if let Err(error) = result {
            let rollback = replace_file_atomically(&state.sprite_path, &state.old_png, &state.new_png);
            return match rollback {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(format!(
                    "{error}; restoring refreshed tile-set sprite failed: {rollback_error}"
                )),
            };
        }
        with_editor(|editor| editor.save());
        Ok(())
    }

    fn redo_refresh(state: &RefreshState, set_id: TileSetId) -> Result<(), String> {
        let previous_ids = state
            .before
            .0
            .tile_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        with_editor(|editor| {
            if editor.game.asset_registry.record(state.sprite_key) != Some(&state.sprite_record) {
                return Err("Tile-set sprite registration changed after undo".to_string());
            }
            if tile_set_snapshot(editor, set_id)? != state.before {
                return Err("Tile set changed after undo".to_string());
            }
            if state.after.0.tile_ids.iter().any(|tile_id| {
                !previous_ids.contains(tile_id) && editor.game.tile_registry.get(*tile_id).is_some()
            }) {
                return Err("A refreshed tile definition ID is already in use".to_string());
            }
            Ok(())
        })?;
        replace_file_atomically(&state.sprite_path, &state.old_png, &state.new_png)?;
        let result = with_editor(|editor| {
            let Some(current) = editor.game.tile_registry.remove_set(set_id) else {
                return Err("Tile set disappeared while redoing refresh".to_string());
            };
            if current != state.before {
                editor.game.tile_registry.restore_set(current.0, current.1);
                return Err("Tile set changed while redoing refresh".to_string());
            }
            editor
                .game
                .tile_registry
                .restore_set(state.after.0.clone(), state.after.1.clone());
            Ok(())
        });
        if let Err(error) = result {
            let rollback = replace_file_atomically(&state.sprite_path, &state.new_png, &state.old_png);
            return match rollback {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(format!(
                    "{error}; restoring original tile-set sprite failed: {rollback_error}"
                )),
            };
        }
        with_editor(|editor| editor.save());
        Ok(())
    }
}

impl EditorCommand for RefreshAsepriteTilesetCmd {
    fn execute(&mut self) {
        if self.is_applied {
            return;
        }
        let result = match self.state.as_ref() {
            Some(state) => Self::redo_refresh(state, self.set_id).map(|()| state.clone()),
            None => self.apply_refresh(),
        };
        match result {
            Ok(state) => {
                self.state = Some(state);
                self.is_applied = true;
            }
            Err(error) => push_toast(format!("Aseprite tile-set refresh failed: {error}"), 3.0),
        }
    }

    fn undo(&mut self) {
        if !self.is_applied {
            return;
        }
        let Some(state) = &self.state else {
            return;
        };
        match Self::undo_refresh(state, self.set_id) {
            Ok(()) => self.is_applied = false,
            Err(error) => push_toast(format!("Undo Aseprite tile-set refresh failed: {error}"), 3.0),
        }
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        matches!(current_mode, EditorMode::Room(_))
    }
}

fn validate_choices(
    preview: &TileSetRefreshPreview,
    exported_sheet: &GridSheetExport,
    choices: &BTreeMap<TileDefId, TileSetRefreshChoice>,
) -> Result<(), String> {
    let unresolved = preview.reconciliation.unresolved_ids();
    let supplied = choices.keys().copied().collect::<BTreeSet<_>>();
    if unresolved != supplied {
        return Err("Every removed or ambiguous tile needs an explicit refresh choice".to_string());
    }
    let mut valid_cells = preview
        .reconciliation
        .matches
        .values()
        .chain(preview.reconciliation.added.iter())
        .copied()
        .collect::<BTreeSet<_>>();
    for cells in preview.reconciliation.ambiguous.values() {
        valid_cells.extend(cells.iter().copied());
    }
    let mut assigned = preview
        .reconciliation
        .matches
        .values()
        .copied()
        .collect::<BTreeSet<_>>();
    if assigned.len() != preview.reconciliation.matches.len() {
        return Err("Multiple tile IDs were matched to the same source cell".to_string());
    }
    for (&tile_id, choice) in choices {
        if let TileSetRefreshChoice::AssignTo(cell) = choice {
            if !valid_cells.contains(cell) {
                return Err("Refresh choice refers to a cell outside the new source".to_string());
            }
            if let Some(candidates) = preview.reconciliation.ambiguous.get(&tile_id) {
                if !candidates.contains(cell) {
                    return Err(
                        "Ambiguous tile choice must select one of its matching cells".to_string(),
                    );
                }
            }
            if !assigned.insert(*cell) {
                return Err("Refresh choices assign multiple tile IDs to one source cell".to_string());
            }
        }
    }
    let cells = grid_cells_for_regions(exported_sheet.grid, &exported_sheet.regions)?;
    if cells.into_iter().collect::<BTreeSet<_>>() != valid_cells {
        return Err("Refresh preview does not match the exported source grid".to_string());
    }
    Ok(())
}

fn refresh_entries(
    preview: &TileSetRefreshPreview,
    exported_sheet: &GridSheetExport,
    choices: &BTreeMap<TileDefId, TileSetRefreshChoice>,
) -> Result<Vec<TileSetRefreshEntry>, String> {
    let mut ids_by_cell = BTreeMap::new();
    for (&tile_id, &cell) in &preview.reconciliation.matches {
        ids_by_cell.insert(cell, tile_id);
    }
    for (&tile_id, choice) in choices {
        if let TileSetRefreshChoice::AssignTo(cell) = choice {
            ids_by_cell.insert(*cell, tile_id);
        }
    }
    let cells = grid_cells_for_regions(exported_sheet.grid, &exported_sheet.regions)?;
    if cells.len() != exported_sheet.regions.len() {
        return Err("Refreshed tile regions do not match the source grid".to_string());
    }
    let entries = cells
        .into_iter()
        .zip(exported_sheet.regions.iter().copied())
        .map(|(cell, region)| TileSetRefreshEntry {
            existing_tile_id: ids_by_cell.remove(&cell),
            cell,
            region,
        })
        .collect::<Vec<_>>();
    if !ids_by_cell.is_empty() {
        return Err("Refresh choices refer to cells outside the new source grid".to_string());
    }
    Ok(entries)
}

fn collect_refresh_inputs(set_id: TileSetId) -> Result<RefreshInputs, String> {
    let (source, sprite_key, sprite_record, old_regions, placement_counts) = with_editor(|editor| {
        let set = editor
            .game
            .tile_registry
            .get_set(set_id)
            .ok_or_else(|| "Tile set is no longer registered".to_string())?;
        let source = set
            .source
            .clone()
            .ok_or_else(|| "Tile set has no Aseprite source identity".to_string())?;
        if source.grid != set.grid || source.entry_cells.len() != set.tile_ids.len() {
            return Err("Tile set source metadata is inconsistent".to_string());
        }
        let sprite_key = AssetKey::Sprite(set.sprite_id);
        let sprite_record = editor
            .game
            .asset_registry
            .record(sprite_key)
            .cloned()
            .ok_or_else(|| "Tile-set sprite is not registered".to_string())?;
        let old_regions = set
            .tile_ids
            .iter()
            .map(|tile_id| {
                set.region_for(*tile_id)
                    .map(|region| (*tile_id, region))
                    .ok_or_else(|| "Tile set is missing an entry region".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        if source.entry_cells.keys().any(|tile_id| !set.tile_ids.contains(tile_id)) {
            return Err("Tile set source metadata refers to an unknown tile ID".to_string());
        }
        let placement_counts = set
            .tile_ids
            .iter()
            .map(|tile_id| {
                (
                    *tile_id,
                    editor.game.ecs.tile_entities_for_definition(*tile_id).len(),
                )
            })
            .collect::<BTreeMap<_, _>>();
        Ok((source, sprite_key, sprite_record, old_regions, placement_counts))
    })?;

    let resources_root = resources_folder_current();
    let canonical_root = resources_root
        .canonicalize()
        .map_err(|error| format!("Failed to resolve Resources directory: {error}"))?;
    let source_file = resources_root.join(source.source_path.as_path());
    validate_source_file(&source_file)?;
    let canonical_source = source_file
        .canonicalize()
        .map_err(|error| format!("Failed to resolve Aseprite source: {error}"))?;
    if !canonical_source.starts_with(&canonical_root) || !canonical_source.is_file() {
        return Err("Aseprite source path is outside Resources or is not a file".to_string());
    }
    let sprite_resource_path = ResourceKey::from_native(&sprite_record.path)
        .map_err(|error| format!("Tile-set sprite has an unsafe resource path: {error}"))?;
    let sprite_path = resources_root.join(sprite_resource_path.as_path());
    let metadata = fs::symlink_metadata(&sprite_path)
        .map_err(|error| format!("Failed to inspect tile-set sprite: {error}"))?;
    if metadata.file_type().is_symlink() {
        return Err("Tile-set sprite path cannot be a symbolic link".to_string());
    }
    let canonical_sprite_path = sprite_path
        .canonicalize()
        .map_err(|error| format!("Failed to resolve tile-set sprite: {error}"))?;
    if !canonical_sprite_path.starts_with(&canonical_root) || !canonical_sprite_path.is_file() {
        return Err("Tile-set sprite path is outside Resources or is not a file".to_string());
    }
    let old_png = fs::read(&sprite_path)
        .map_err(|error| format!("Failed to read tile-set sprite: {error}"))?;
    Ok(RefreshInputs {
        source,
        sprite_key,
        sprite_record,
        sprite_path,
        old_png,
        old_regions,
        placement_counts,
    })
}

fn tile_set_snapshot(
    editor: &crate::app::Editor,
    set_id: TileSetId,
) -> Result<TileSetSnapshot, String> {
    let set = editor
        .game
        .tile_registry
        .get_set(set_id)
        .cloned()
        .ok_or_else(|| "Tile set could not be read after refresh".to_string())?;
    let definitions = set
        .tile_ids
        .iter()
        .map(|tile_id| {
            editor
                .game
                .tile_registry
                .get(*tile_id)
                .cloned()
                .map(|definition| (*tile_id, definition))
                .ok_or_else(|| "Tile definition could not be read after refresh".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((set, definitions))
}
