use super::*;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::tilemap::ImportAsepriteTilesetCmd;
use crate::tilemap::aseprite_import::grid_sheet::GridSheetExport;
use engine_core::assets::AssetKey;
use engine_core::ecs::{SpriteId, TilePlacement};
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::tiles::{GridCell, TileGrid, TileRegion};
use engine_core::worlds::RoomLayer;
use std::fs;
use std::path::{Path, PathBuf};

fn source_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/tilemap/aseprite_import/fixtures/grid_sheet.aseprite")
}

fn exported_sheet() -> GridSheetExport {
    GridSheetExport {
            png_bytes: b"deterministic test PNG".to_vec(),
            image_width: 16,
            image_height: 16,
            grid: TileGrid {
                tile_width: 8,
                tile_height: 8,
                margin_x: 0,
                margin_y: 0,
                spacing_x: 0,
                spacing_y: 0,
            },
            regions: vec![
                TileRegion { x: 0, y: 0, width: 8, height: 8 },
                TileRegion { x: 8, y: 0, width: 8, height: 8 },
                TileRegion { x: 0, y: 8, width: 8, height: 8 },
                TileRegion { x: 8, y: 8, width: 8, height: 8 },
        ],
    }
}

fn command() -> ImportAsepriteTilesetCmd {
    ImportAsepriteTilesetCmd::from_exported_sheet(source_fixture(), exported_sheet())
}

fn imported_set_id() -> engine_core::tiles::TileSetId {
    with_editor(|editor| {
        editor
            .game
            .tile_registry
            .iter_sets()
            .map(|(set_id, _)| set_id)
            .max_by_key(|set_id| set_id.0)
            .expect("imported tile set should exist")
    })
}

#[test]
fn aseprite_tileset_cmd_reuses_in_project_source_and_undo_keeps_the_original() {
    let _ctx = setup_editor("aseprite_tileset_import_in_place_source");
    let resources = resources_folder_current();
    let source_path = resources.join("assets/sprites/tiles/in_place.aseprite");
    fs::create_dir_all(source_path.parent().unwrap()).expect("source folder should be created");
    fs::copy(source_fixture(), &source_path).expect("source fixture should be copied into Resources");
    let source_bytes = fs::read(&source_path).expect("source bytes should be readable");
    let sprite_path = source_path.with_extension("png");
    let duplicate_source = resources.join("assets/tile_sources/in_place.aseprite");
    let mut command = ImportAsepriteTilesetCmd::from_exported_sheet(source_path.clone(), exported_sheet());

    command.execute();

    assert_eq!(fs::read(&source_path).expect("original source should remain"), source_bytes);
    assert!(sprite_path.is_file());
    assert!(!duplicate_source.exists());
    let set_id = imported_set_id();
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).expect("set should exist");
        assert_eq!(
            set.source.as_ref().expect("source link should exist").source_path.as_str(),
            "assets/sprites/tiles/in_place.aseprite",
        );
        assert_eq!(
            editor.game.sprite_manager.path_for_id(set.sprite_id),
            Some(Path::new("sprites/tiles/in_place.png")),
        );
    });

    command.undo();

    assert_eq!(fs::read(&source_path).expect("undo must preserve original source"), source_bytes);
    assert!(!sprite_path.exists());
    assert!(!duplicate_source.exists());

    command.execute();

    assert!(source_path.is_file());
    assert!(sprite_path.is_file());
    assert!(!duplicate_source.exists());
}

#[cfg(unix)]
#[test]
fn aseprite_tileset_cmd_rejects_in_resources_source_symlink_that_escapes_resources() {
    let _ctx = setup_editor("aseprite_tileset_import_source_symlink_escape");
    let resources = resources_folder_current();
    let source_path = resources.join("assets/sprites/tiles/escaped.aseprite");
    fs::create_dir_all(source_path.parent().unwrap()).expect("source folder should be created");
    std::os::unix::fs::symlink(source_fixture(), &source_path)
        .expect("source symlink should be created");
    let grid = TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 0,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    };

    let error = ImportAsepriteTilesetCmd::new(source_path, grid)
        .expect_err("an in-Resources symlink escaping Resources should be rejected");

    assert!(error.contains("resolves outside Resources"));
}

#[test]
fn aseprite_tileset_cmd_import_registers_grid_source_and_preserves_room_placements() {
    let _ctx = setup_editor("aseprite_tileset_import_success");
    let (placement, original_tile, room_id) = with_editor(|editor| {
        let world_id = editor.game.current_world_id.expect("test game should have a world");
        let room_id = editor
            .game
            .current_world()
            .rooms()
            .first()
            .map(|room| room.id)
            .expect("test game should have a room");
        editor
            .game
            .get_world_mut(world_id)
            .expect("test game should resolve its world")
            .current_room_id = Some(room_id);
        let Ok(set_id) = editor.game.tile_registry.create_grid_set(
            "Existing".to_string(),
            SpriteId(99),
            TileGrid {
                tile_width: 8,
                tile_height: 8,
                margin_x: 0,
                margin_y: 0,
                spacing_x: 0,
                spacing_y: 0,
            },
            8,
            8,
        ) else {
            panic!("existing tile set should be created");
        };
        let tile_id = editor.game.tile_registry.get_set(set_id).unwrap().tile_ids[0];
        let placement = editor
            .game
            .ecs
            .create_entity()
            .with(TilePlacement::new(tile_id, 2, 3))
            .with_current_room_layer(room_id, RoomLayer::Front)
            .finish();
        (placement, tile_id, room_id)
    });

    command().execute();

    let set_id = imported_set_id();
    let source_path = resources_folder_current().join("assets/tile_sources/grid_sheet.aseprite");
    let png_path = resources_folder_current().join("assets/sprites/grid_sheet.png");
    assert!(source_path.is_file());
    assert_eq!(fs::read(&png_path).unwrap(), b"deterministic test PNG");
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).unwrap();
        assert_eq!(set.name, "grid_sheet");
        assert_eq!(set.tile_ids.len(), 4);
        assert_eq!(
            editor.game.sprite_manager.path_for_id(set.sprite_id),
            Some(Path::new("sprites/grid_sheet.png")),
        );
        assert_eq!(
            set.source.as_ref().unwrap().source_path.as_str(),
            "assets/tile_sources/grid_sheet.aseprite",
        );
        assert_eq!(
            set.source.as_ref().unwrap().entry_cells,
            [
                (set.tile_ids[0], GridCell { column: 0, row: 0 }),
                (set.tile_ids[1], GridCell { column: 1, row: 0 }),
                (set.tile_ids[2], GridCell { column: 0, row: 1 }),
                (set.tile_ids[3], GridCell { column: 1, row: 1 }),
            ]
            .into_iter()
            .collect(),
        );
        assert!(editor.game.asset_registry.key_for_full_path(&png_path).is_some());
        assert!(editor
            .game
            .asset_registry
            .key_for_full_path(&source_path)
            .is_none());
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(placement),
            Some(&TilePlacement::new(original_tile, 2, 3)),
        );
        assert_eq!(
            editor
                .game
                .ecs
                .tile_entity_at(room_id, RoomLayer::Front, 2, 3),
            Some(placement),
        );
    });
}

#[test]
fn aseprite_tileset_cmd_when_registry_conflicts_then_rolls_back_files_and_tile_data() {
    let _ctx = setup_editor("aseprite_tileset_import_rollback");
    with_editor(|editor| {
        editor
            .game
            .asset_registry
            .register_asset_relative_path(
                AssetKey::Sprite(SpriteId(90)),
                "sprites/grid_sheet.png",
            )
            .expect("conflicting asset path should be recorded");
    });

    command().execute();

    assert!(!resources_folder_current()
        .join("assets/tile_sources/grid_sheet.aseprite")
        .exists());
    assert!(!resources_folder_current()
        .join("assets/sprites/grid_sheet.png")
        .exists());
    with_editor(|editor| {
        assert!(editor.game.tile_registry.iter_sets().next().is_none());
        assert!(editor
            .game
            .asset_registry
            .record(AssetKey::Sprite(SpriteId(90)))
            .is_some());
        assert!(editor
            .game
            .asset_registry
            .record(AssetKey::Sprite(SpriteId(1)))
            .is_none());
    });
}

#[test]
fn aseprite_tileset_cmd_undo_redo_restores_the_same_set_and_sprite_ids() {
    let _ctx = setup_editor("aseprite_tileset_import_undo_redo");
    let mut command = command();

    command.execute();
    let set_id = imported_set_id();
    let tile_ids = with_editor(|editor| {
        editor.game.tile_registry.get_set(set_id).unwrap().tile_ids.clone()
    });
    let sprite_key = with_editor(|editor| {
        editor
            .game
            .asset_registry
            .key_for_full_path(resources_folder_current().join("assets/sprites/grid_sheet.png"))
            .expect("derived PNG should be registered")
    });
    let AssetKey::Sprite(sprite_id) = sprite_key else {
        panic!("derived PNG should have a sprite key");
    };

    command.undo();

    assert!(!resources_folder_current()
        .join("assets/tile_sources/grid_sheet.aseprite")
        .exists());
    assert!(!resources_folder_current()
        .join("assets/sprites/grid_sheet.png")
        .exists());
    with_editor(|editor| {
        assert!(editor.game.tile_registry.get_set(set_id).is_none());
        assert!(editor.game.asset_registry.record(sprite_key).is_none());
        assert_eq!(editor.game.sprite_manager.path_for_id(sprite_id), None);
    });

    command.execute();

    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).unwrap();
        assert_eq!(set.tile_ids, tile_ids);
        assert!(editor.game.asset_registry.record(sprite_key).is_some());
        assert_eq!(
            editor.game.sprite_manager.path_for_id(set.sprite_id),
            Some(Path::new("sprites/grid_sheet.png")),
        );
    });
    assert!(resources_folder_current()
        .join("assets/tile_sources/grid_sheet.aseprite")
        .is_file());
    assert!(resources_folder_current()
        .join("assets/sprites/grid_sheet.png")
        .is_file());
}

#[path = "aseprite_tileset_refresh_cmd_tests.rs"]
mod refresh;
