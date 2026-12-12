use super::TileSetSnapshot;
use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::editor_global::push_toast;
use crate::commands::tilemap::aseprite_tileset_import_files::{
    create_parent_directories, import_paths, remove_created_directories, write_new_file,
};
use crate::tilemap::aseprite_import::grid_sheet::{
    GridSheetExport, grid_cells_for_regions, prepare_grid_sheet,
};
use crate::with_editor;
use engine_core::assets::{AssetKey, AssetRecord, AssetRegistry};
use engine_core::ecs::SpriteId;
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::tiles::{GridCell, TileDefId, TileGrid, TileSetId, TileSetSource};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
struct ImportedTileSet {
    set_id: TileSetId,
    set: TileSetSnapshot,
    sprite_key: AssetKey,
    sprite_id: SpriteId,
    sprite_record: AssetRecord,
    source_path: PathBuf,
    sprite_path: PathBuf,
    owns_source: bool,
    source_bytes: Vec<u8>,
    sprite_bytes: Vec<u8>,
    created_directories: Vec<PathBuf>,
}

/// Undoable import of a single-frame Aseprite grid sheet.
#[derive(Debug)]
pub struct ImportAsepriteTilesetCmd {
    source_file: PathBuf,
    exported_sheet: GridSheetExport,
    imported: Option<ImportedTileSet>,
    is_applied: bool,
}

impl ImportAsepriteTilesetCmd {
    /// Exports and validates an Aseprite source before creating its import command.
    pub fn new(source_file: impl Into<PathBuf>, grid: TileGrid) -> Result<Self, String> {
        let source_file = source_file.into();
        import_paths(&source_file)?;
        let exported_sheet = prepare_grid_sheet(&source_file, grid)?;
        Ok(Self {
            source_file,
            exported_sheet,
            imported: None,
            is_applied: false,
        })
    }

    #[cfg(test)]
    pub(crate) fn from_exported_sheet(
        source_file: PathBuf,
        exported_sheet: GridSheetExport,
    ) -> Self {
        Self {
            source_file,
            exported_sheet,
            imported: None,
            is_applied: false,
        }
    }

    fn import(&self) -> Result<ImportedTileSet, String> {
        let paths = import_paths(&self.source_file)?;
        let source_bytes = fs::read(&self.source_file)
            .map_err(|error| format!("Failed to read Aseprite source file: {error}"))?;
        if (paths.copy_source && paths.source_path.exists()) || paths.sprite_path.exists() {
            return Err("An Aseprite tile-set import with this name already exists".to_string());
        }

        let resources_root = resources_folder_current();
        let targets = if paths.copy_source {
            vec![paths.source_path.as_path(), paths.sprite_path.as_path()]
        } else {
            vec![paths.sprite_path.as_path()]
        };
        let created_directories = create_parent_directories(&targets, &resources_root)?;
        if paths.copy_source {
            if let Err(error) = write_new_file(&paths.source_path, &source_bytes) {
                remove_created_directories(&created_directories);
                return Err(format!("Failed to copy Aseprite source file: {error}"));
            }
        }
        if let Err(error) = write_new_file(&paths.sprite_path, &self.exported_sheet.png_bytes) {
            if paths.copy_source {
                let _ = fs::remove_file(&paths.source_path);
            }
            remove_created_directories(&created_directories);
            return Err(format!("Failed to write derived sprite PNG: {error}"));
        }

        let result = with_editor(|editor| {
            let sprite_id = next_sprite_id(&editor.game.asset_registry);
            let sprite_key = AssetKey::Sprite(sprite_id);
            editor
                .game
                .asset_registry
                .register_asset_relative_path(sprite_key, paths.sprite_asset_path.clone())
                .map_err(|error| format!("Failed to register derived sprite: {error}"))?;

            let set_id = match editor.game.tile_registry.create_grid_set(
                paths.set_name.clone(),
                sprite_id,
                self.exported_sheet.grid,
                self.exported_sheet.image_width,
                self.exported_sheet.image_height,
            ) {
                Ok(set_id) => set_id,
                Err(error) => {
                    editor.game.asset_registry.remove_record(sprite_key);
                    return Err(format!("Invalid tile-set grid: {error}"));
                }
            };

            let Some(set) = editor.game.tile_registry.get_set(set_id) else {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err("Created tile set could not be read back".to_string());
            };
            let entry_cells = match entry_cells(set.tile_ids.as_slice(), &self.exported_sheet) {
                Ok(entry_cells) => entry_cells,
                Err(error) => {
                    editor.game.tile_registry.remove_set(set_id);
                    editor.game.asset_registry.remove_record(sprite_key);
                    return Err(error);
                }
            };
            let source = TileSetSource {
                source_path: paths.source_key.clone(),
                grid: self.exported_sheet.grid,
                entry_cells,
            };
            if editor
                .game
                .tile_registry
                .replace_set_source(set_id, Some(source))
                .is_err()
            {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err("Created tile set could not store its Aseprite source".to_string());
            }

            let Some(set) = editor.game.tile_registry.get_set(set_id).cloned() else {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err("Imported tile set could not be read back".to_string());
            };
            let definitions = set
                .tile_ids
                .iter()
                .filter_map(|tile_id| {
                    editor
                        .game
                        .tile_registry
                        .get(*tile_id)
                        .cloned()
                        .map(|definition| (*tile_id, definition))
                })
                .collect::<Vec<_>>();
            if definitions.len() != set.tile_ids.len() {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err("Imported tile definitions could not be read back".to_string());
            }
            let Some(sprite_record) = editor.game.asset_registry.record(sprite_key).cloned() else {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err("Registered sprite could not be read back".to_string());
            };
            let Some(sprite_path) = editor.game.asset_registry.relative_path(sprite_key) else {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err("Registered sprite path could not be read back".to_string());
            };
            if let Err(error) = editor
                .game
                .sprite_manager
                .register_asset_path(sprite_id, sprite_path)
            {
                editor.game.tile_registry.remove_set(set_id);
                editor.game.asset_registry.remove_record(sprite_key);
                return Err(format!("Failed to register sprite path: {error}"));
            }

            Ok(ImportedTileSet {
                set_id,
                set: (set, definitions),
                sprite_key,
                sprite_id,
                sprite_record,
                source_path: paths.source_path.clone(),
                sprite_path: paths.sprite_path.clone(),
                owns_source: paths.copy_source,
                source_bytes: source_bytes.clone(),
                sprite_bytes: self.exported_sheet.png_bytes.clone(),
                created_directories: created_directories.clone(),
            })
        });

        match result {
            Ok(imported) => {
                with_editor(|editor| editor.save());
                Ok(imported)
            }
            Err(error) => {
                let _ = fs::remove_file(&paths.sprite_path);
                if paths.copy_source {
                    let _ = fs::remove_file(&paths.source_path);
                }
                remove_created_directories(&created_directories);
                Err(error)
            }
        }
    }

    fn redo_import(imported: &mut ImportedTileSet) -> Result<(), String> {
        if (imported.owns_source && imported.source_path.exists()) || imported.sprite_path.exists() {
            return Err("An imported Aseprite file already exists at the destination".to_string());
        }
        if !imported.owns_source {
            let current_source = fs::read(&imported.source_path)
                .map_err(|error| format!("Failed to read original Aseprite source: {error}"))?;
            if current_source != imported.source_bytes {
                return Err("Original Aseprite source changed after import".to_string());
            }
        }
        let targets = if imported.owns_source {
            vec![imported.source_path.as_path(), imported.sprite_path.as_path()]
        } else {
            vec![imported.sprite_path.as_path()]
        };
        let created_directories = create_parent_directories(&targets, &resources_folder_current())?;
        if imported.owns_source {
            if let Err(error) = write_new_file(&imported.source_path, &imported.source_bytes) {
                remove_created_directories(&created_directories);
                return Err(format!("Failed to restore Aseprite source file: {error}"));
            }
        }
        if let Err(error) = write_new_file(&imported.sprite_path, &imported.sprite_bytes) {
            if imported.owns_source {
                let _ = fs::remove_file(&imported.source_path);
            }
            remove_created_directories(&created_directories);
            return Err(format!("Failed to restore derived sprite PNG: {error}"));
        }

        let result = with_editor(|editor| {
            if editor.game.tile_registry.get_set(imported.set_id).is_some() {
                return Err("Tile-set ID is already in use".to_string());
            }
            editor
                .game
                .asset_registry
                .insert(imported.sprite_key, imported.sprite_record.clone())
                .map_err(|error| {
                    format!("Failed to restore derived sprite registration: {error}")
                })?;
            let Some(sprite_path) = editor.game.asset_registry.relative_path(imported.sprite_key)
            else {
                editor.game.asset_registry.remove_record(imported.sprite_key);
                return Err("Restored sprite path could not be read back".to_string());
            };
            if let Err(error) = editor
                .game
                .sprite_manager
                .register_asset_path(imported.sprite_id, sprite_path)
            {
                editor.game.asset_registry.remove_record(imported.sprite_key);
                return Err(format!("Failed to restore sprite path: {error}"));
            }
            editor
                .game
                .tile_registry
                .restore_set(imported.set.0.clone(), imported.set.1.clone());
            Ok(())
        });

        match result {
            Ok(()) => {
                imported.created_directories = created_directories;
                with_editor(|editor| editor.save());
                Ok(())
            }
            Err(error) => {
                let _ = fs::remove_file(&imported.sprite_path);
                if imported.owns_source {
                    let _ = fs::remove_file(&imported.source_path);
                }
                remove_created_directories(&created_directories);
                Err(error)
            }
        }
    }

    fn undo_import(imported: &ImportedTileSet) -> Result<(), String> {
        if imported.owns_source {
            fs::remove_file(&imported.source_path)
                .map_err(|error| format!("Failed to remove imported Aseprite source: {error}"))?;
        }
        if let Err(error) = fs::remove_file(&imported.sprite_path) {
            if imported.owns_source {
                let _ = write_new_file(&imported.source_path, &imported.source_bytes);
            }
            return Err(format!("Failed to remove derived sprite PNG: {error}"));
        }

        let result = with_editor(|editor| {
            let Some(set) = editor.game.tile_registry.remove_set(imported.set_id) else {
                let _ = editor.game.asset_registry.insert(
                    imported.sprite_key,
                    imported.sprite_record.clone(),
                );
                return Err("Imported tile set is no longer registered".to_string());
            };
            let Some(sprite_record) = editor.game.asset_registry.remove_record(imported.sprite_key)
            else {
                editor.game.tile_registry.restore_set(set.0, set.1);
                return Err("Derived sprite registration is no longer present".to_string());
            };
            if sprite_record != imported.sprite_record {
                let _ = editor.game.asset_registry.insert(imported.sprite_key, sprite_record);
                editor.game.tile_registry.restore_set(set.0, set.1);
                return Err("Derived sprite registration changed after import".to_string());
            }
            editor
                .game
                .sprite_manager
                .unregister_asset_path(imported.sprite_id);
            Ok(())
        });

        if let Err(error) = result {
            if imported.owns_source {
                let _ = write_new_file(&imported.source_path, &imported.source_bytes);
            }
            let _ = write_new_file(&imported.sprite_path, &imported.sprite_bytes);
            return Err(error);
        }

        remove_created_directories(&imported.created_directories);
        with_editor(|editor| editor.save());
        Ok(())
    }
}

impl EditorCommand for ImportAsepriteTilesetCmd {
    fn execute(&mut self) {
        if self.is_applied {
            return;
        }
        let result = match self.imported.as_mut() {
            Some(imported) => Self::redo_import(imported).map(|()| imported.clone()),
            None => self.import(),
        };
        match result {
            Ok(imported) => {
                self.imported = Some(imported);
                self.is_applied = true;
            }
            Err(error) => push_toast(format!("Aseprite tile-set import failed: {error}"), 3.0),
        }
    }

    fn undo(&mut self) {
        if !self.is_applied {
            return;
        }
        let Some(imported) = &self.imported else {
            return;
        };
        match Self::undo_import(imported) {
            Ok(()) => self.is_applied = false,
            Err(error) => push_toast(format!("Undo Aseprite tile-set import failed: {error}"), 3.0),
        }
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        matches!(current_mode, EditorMode::Room(_))
    }
}

fn entry_cells(
    tile_ids: &[TileDefId],
    exported_sheet: &GridSheetExport,
) -> Result<BTreeMap<TileDefId, GridCell>, String> {
    if tile_ids.len() != exported_sheet.regions.len() {
        return Err("Tile-set regions do not match the exported grid".to_string());
    }
    let cells = grid_cells_for_regions(exported_sheet.grid, &exported_sheet.regions)?;
    Ok(tile_ids.iter().copied().zip(cells).collect())
}

fn next_sprite_id(registry: &AssetRegistry) -> SpriteId {
    let mut candidate = 1;
    while registry.record(AssetKey::Sprite(SpriteId(candidate))).is_some() {
        candidate += 1;
    }
    SpriteId(candidate)
}
