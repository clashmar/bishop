use super::*;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::tilemap::{RefreshAsepriteTilesetCmd, TileSetRefreshChoice};
use crate::tilemap::aseprite_import::grid_sheet::GridSheetExport;
use crate::tilemap::aseprite_import::refresh::TileSetRefreshPreview;
use engine_core::assets::AssetKey;
use engine_core::ecs::{SpriteId, TilePlacement};
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::storage::resource_manifest::ResourceKey;
use engine_core::tiles::{
    GridCell, TileDefId, TileGrid, TileRegion, TileSetSource, TileSourceReconciliation,
    tile_definition_component_snapshot,
};
use engine_core::worlds::RoomLayer;
use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Cursor;

fn grid() -> TileGrid {
    TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 0,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    }
}

fn solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let pixels = (0..width * height)
        .flat_map(|_| color)
        .collect::<Vec<_>>();
    let mut bytes = Cursor::new(Vec::new());
    PngEncoder::new(&mut bytes)
        .write_image(
            &pixels,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .expect("test PNG should encode");
    bytes.into_inner()
}

#[test]
fn aseprite_tileset_refresh_when_user_cancels_unresolved_choice_then_changes_nothing() {
    let _ctx = setup_editor("aseprite_tileset_refresh_cancel");
    let tile_id = TileDefId(4);
    let grid = grid();
    let preview = TileSetRefreshPreview {
        reconciliation: TileSourceReconciliation {
            removed: BTreeSet::from([tile_id]),
            ..TileSourceReconciliation::default()
        },
        affected_placement_counts: BTreeMap::from([(tile_id, 0)]),
    };
    let sheet = GridSheetExport {
        png_bytes: vec![1, 2, 3],
        image_width: 8,
        image_height: 8,
        grid,
        regions: vec![TileRegion { x: 0, y: 0, width: 8, height: 8 }],
    };
    let before = with_editor(|editor| {
        (
            editor.game.tile_registry.len(),
            editor.game.tile_registry.iter_sets().count(),
        )
    });

    let result = RefreshAsepriteTilesetCmd::new(
        engine_core::tiles::TileSetId(1),
        sheet,
        preview,
        BTreeMap::<TileDefId, TileSetRefreshChoice>::new(),
    );

    assert!(result.is_err());
    assert_eq!(
        with_editor(|editor| {
            (
                editor.game.tile_registry.len(),
                editor.game.tile_registry.iter_sets().count(),
            )
        }),
        before,
    );
}

#[test]
fn aseprite_tileset_refresh_when_source_is_missing_then_leaves_registry_and_sprite_unchanged() {
    let _ctx = setup_editor("aseprite_tileset_refresh_missing_source");
    let resources_root = resources_folder_current();
    let sprite_path = resources_root.join("assets/sprites/missing_source.png");
    fs::create_dir_all(sprite_path.parent().unwrap()).expect("sprite folder should be created");
    let old_png = solid_png(8, 8, [1, 2, 3, 255]);
    let new_png = solid_png(8, 8, [4, 5, 6, 255]);
    fs::write(&sprite_path, &old_png).expect("old PNG should be written");
    let (set_id, tile_id, source) = with_editor(|editor| {
        let sprite_id = SpriteId(79);
        editor
            .game
            .asset_registry
            .register_asset_relative_path(
                AssetKey::Sprite(sprite_id),
                "sprites/missing_source.png",
            )
            .expect("sprite should be registered");
        let set_id = editor
            .game
            .tile_registry
            .create_grid_set("Missing Source".to_string(), sprite_id, grid(), 8, 8)
            .expect("old source should fit the grid");
        let tile_id = editor.game.tile_registry.get_set(set_id).unwrap().tile_ids[0];
        let source = TileSetSource {
            source_path: ResourceKey::from_wire("assets/tile_sources/missing.aseprite")
                .expect("source key should be valid"),
            grid: grid(),
            entry_cells: BTreeMap::from([(tile_id, GridCell { column: 0, row: 0 })]),
        };
        editor
            .game
            .tile_registry
            .replace_set_source(set_id, Some(source.clone()))
            .expect("source metadata should be stored");
        (set_id, tile_id, source)
    });
    let region = TileRegion { x: 0, y: 0, width: 8, height: 8 };
    let sheet = GridSheetExport {
        png_bytes: new_png,
        image_width: 8,
        image_height: 8,
        grid: grid(),
        regions: vec![region],
    };
    let preview = crate::tilemap::aseprite_import::refresh::preview_source_refresh(
        &source,
        &old_png,
        &[(tile_id, region)],
        &sheet,
        &BTreeMap::new(),
    )
    .expect("source change should produce a preview");
    let mut command = RefreshAsepriteTilesetCmd::new(
        set_id,
        sheet,
        preview,
        BTreeMap::new(),
    )
    .expect("changed tile needs no resolution choice");

    command.execute();

    assert_eq!(fs::read(&sprite_path).unwrap(), old_png);
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).unwrap();
        assert_eq!(set.source.as_ref(), Some(&source));
        assert_eq!(set.tile_ids, vec![tile_id]);
    });
}

#[test]
fn aseprite_tileset_refresh_when_preview_has_no_changes_then_rejects_no_op_command() {
    let tile_id = TileDefId(3);
    let cell = GridCell { column: 0, row: 0 };
    let preview = TileSetRefreshPreview {
        reconciliation: TileSourceReconciliation {
            matches: BTreeMap::from([(tile_id, cell)]),
            ..TileSourceReconciliation::default()
        },
        affected_placement_counts: BTreeMap::new(),
    };
    let sheet = GridSheetExport {
        png_bytes: vec![1, 2, 3],
        image_width: 8,
        image_height: 8,
        grid: grid(),
        regions: vec![TileRegion { x: 0, y: 0, width: 8, height: 8 }],
    };

    let result = RefreshAsepriteTilesetCmd::new(
        engine_core::tiles::TileSetId(1),
        sheet,
        preview,
        BTreeMap::new(),
    );

    assert!(result.unwrap_err().contains("no tile-set changes"));
}

#[test]
fn aseprite_tileset_refresh_when_applied_then_undo_redo_preserves_ids_components_and_placements() {
    let _ctx = setup_editor("aseprite_tileset_refresh_undo_redo");
    let resources_root = resources_folder_current();
    let source_path = resources_root.join("assets/tile_sources/refresh.aseprite");
    let sprite_path = resources_root.join("assets/sprites/refresh.png");
    fs::create_dir_all(source_path.parent().unwrap()).expect("source folder should be created");
    fs::create_dir_all(sprite_path.parent().unwrap()).expect("sprite folder should be created");
    fs::write(&source_path, b"source file").expect("source file should be written");
    let old_png = solid_png(16, 8, [10, 20, 30, 255]);
    let new_png = solid_png(16, 8, [40, 50, 60, 255]);
    fs::write(&sprite_path, &old_png).expect("old PNG should be written");
    let (set_id, tile_ids, placement, room_id, component) = with_editor(|editor| {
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
        let sprite_id = SpriteId(77);
        editor
            .game
            .asset_registry
            .register_asset_relative_path(AssetKey::Sprite(sprite_id), "sprites/refresh.png")
            .expect("sprite should be registered");
        let set_id = editor
            .game
            .tile_registry
            .create_grid_set("Authored Name".to_string(), sprite_id, grid(), 16, 8)
            .expect("old source should fit the grid");
        let tile_ids = editor
            .game
            .tile_registry
            .get_set(set_id)
            .unwrap()
            .tile_ids
            .clone();
        let source = TileSetSource {
            source_path: ResourceKey::from_wire("assets/tile_sources/refresh.aseprite")
                .expect("source key should be valid"),
            grid: grid(),
            entry_cells: BTreeMap::from([
                (tile_ids[0], engine_core::tiles::GridCell { column: 0, row: 0 }),
                (tile_ids[1], engine_core::tiles::GridCell { column: 1, row: 0 }),
            ]),
        };
        editor
            .game
            .tile_registry
            .replace_set_source(set_id, Some(source))
            .expect("source metadata should be stored");
        let component = tile_definition_component_snapshot(Solid(true));
        editor.game.tile_registry.replace(
            tile_ids[0],
            TileDef {
                sprite_id,
                components: vec![component.clone()],
            },
        );
        let placement = editor
            .game
            .ecs
            .create_entity()
            .with(TilePlacement::new(tile_ids[0], 2, 3))
            .with_current_room_layer(room_id, RoomLayer::Front)
            .finish();
        (set_id, tile_ids, placement, room_id, component)
    });
    let regions = [
        (tile_ids[0], TileRegion { x: 0, y: 0, width: 8, height: 8 }),
        (tile_ids[1], TileRegion { x: 8, y: 0, width: 8, height: 8 }),
    ];
    let sheet = GridSheetExport {
        png_bytes: new_png.clone(),
        image_width: 16,
        image_height: 8,
        grid: grid(),
        regions: regions.iter().map(|(_, region)| *region).collect(),
    };
    let preview = crate::tilemap::aseprite_import::refresh::preview_source_refresh(
        &with_editor(|editor| {
            editor
                .game
                .tile_registry
                .get_set(set_id)
                .unwrap()
                .source
                .clone()
                .unwrap()
        }),
        &old_png,
        &regions,
        &sheet,
        &BTreeMap::from([(tile_ids[0], 1), (tile_ids[1], 0)]),
    )
    .expect("source change should produce a preview");
    let mut command = RefreshAsepriteTilesetCmd::new(
        set_id,
        sheet,
        preview,
        BTreeMap::new(),
    )
    .expect("unchanged-grid pixel changes need no resolution choices");

    command.execute();

    assert_eq!(fs::read(&sprite_path).unwrap(), new_png);
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).unwrap();
        assert_eq!(set.name, "Authored Name");
        assert_eq!(set.tile_ids, tile_ids);
        assert_eq!(set.grid, grid());
        assert_eq!(
            editor.game.tile_registry.get(tile_ids[0]).unwrap().components,
            vec![component.clone()],
        );
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(placement),
            Some(&TilePlacement::new(tile_ids[0], 2, 3)),
        );
        assert_eq!(
            editor
                .game
                .ecs
                .tile_entity_at(room_id, RoomLayer::Front, 2, 3),
            Some(placement),
        );
    });

    command.undo();

    assert_eq!(fs::read(&sprite_path).unwrap(), old_png);
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).unwrap();
        assert_eq!(set.tile_ids, tile_ids);
        assert_eq!(
            editor.game.tile_registry.get(tile_ids[0]).unwrap().components,
            vec![component.clone()],
        );
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(placement),
            Some(&TilePlacement::new(tile_ids[0], 2, 3)),
        );
    });

    command.execute();

    assert_eq!(fs::read(&sprite_path).unwrap(), new_png);
    with_editor(|editor| {
        assert_eq!(editor.game.tile_registry.get_set(set_id).unwrap().tile_ids, tile_ids);
        assert_eq!(
            editor.game.tile_registry.get(tile_ids[0]).unwrap().components,
            vec![component],
        );
        assert_eq!(
            editor.game.ecs.get::<TilePlacement>(placement),
            Some(&TilePlacement::new(tile_ids[0], 2, 3)),
        );
    });
}

#[test]
fn aseprite_tileset_refresh_when_content_is_ambiguous_then_applies_explicit_assign_and_remove_choices() {
    let _ctx = setup_editor("aseprite_tileset_refresh_ambiguous_choice");
    let resources_root = resources_folder_current();
    let source_path = resources_root.join("assets/tile_sources/ambiguous.aseprite");
    let sprite_path = resources_root.join("assets/sprites/ambiguous.png");
    fs::create_dir_all(source_path.parent().unwrap()).expect("source folder should be created");
    fs::create_dir_all(sprite_path.parent().unwrap()).expect("sprite folder should be created");
    fs::write(&source_path, b"source file").expect("source file should be written");
    let old_png = solid_png(16, 8, [1, 2, 3, 255]);
    let new_png = solid_png(10, 8, [1, 2, 3, 255]);
    fs::write(&sprite_path, &old_png).expect("old PNG should be written");
    let (set_id, tile_ids) = with_editor(|editor| {
        let sprite_id = SpriteId(78);
        editor
            .game
            .asset_registry
            .register_asset_relative_path(AssetKey::Sprite(sprite_id), "sprites/ambiguous.png")
            .expect("sprite should be registered");
        let set_id = editor
            .game
            .tile_registry
            .create_grid_set("Ambiguous".to_string(), sprite_id, grid(), 16, 8)
            .expect("old source should fit the grid");
        let tile_ids = editor
            .game
            .tile_registry
            .get_set(set_id)
            .unwrap()
            .tile_ids
            .clone();
        let source = TileSetSource {
            source_path: ResourceKey::from_wire("assets/tile_sources/ambiguous.aseprite")
                .expect("source key should be valid"),
            grid: grid(),
            entry_cells: BTreeMap::from([
                (tile_ids[0], GridCell { column: 0, row: 0 }),
                (tile_ids[1], GridCell { column: 1, row: 0 }),
            ]),
        };
        editor
            .game
            .tile_registry
            .replace_set_source(set_id, Some(source))
            .expect("source metadata should be stored");
        (set_id, tile_ids)
    });
    let new_grid = TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 1,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    };
    let sheet = GridSheetExport {
        png_bytes: new_png.clone(),
        image_width: 10,
        image_height: 8,
        grid: new_grid,
        regions: vec![TileRegion { x: 1, y: 0, width: 8, height: 8 }],
    };
    let old_regions = [
        (tile_ids[0], TileRegion { x: 0, y: 0, width: 8, height: 8 }),
        (tile_ids[1], TileRegion { x: 8, y: 0, width: 8, height: 8 }),
    ];
    let source = with_editor(|editor| {
        editor
            .game
            .tile_registry
            .get_set(set_id)
            .unwrap()
            .source
            .clone()
            .unwrap()
    });
    let preview = crate::tilemap::aseprite_import::refresh::preview_source_refresh(
        &source,
        &old_png,
        &old_regions,
        &sheet,
        &BTreeMap::from([(tile_ids[0], 0), (tile_ids[1], 0)]),
    )
    .expect("ambiguous source cells should produce a preview");
    let assigned_cell = GridCell { column: 0, row: 0 };
    assert_eq!(preview.reconciliation.ambiguous.len(), 2);
    let mut choices = BTreeMap::new();
    choices.insert(tile_ids[0], TileSetRefreshChoice::AssignTo(assigned_cell));
    choices.insert(tile_ids[1], TileSetRefreshChoice::Remove);
    let mut command = RefreshAsepriteTilesetCmd::new(set_id, sheet, preview, choices)
        .expect("explicit choices should resolve ambiguous source identity");

    command.execute();

    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).unwrap();
        assert_eq!(set.tile_ids, vec![tile_ids[0]]);
        assert_eq!(
            set.source.as_ref().unwrap().entry_cells,
            BTreeMap::from([(tile_ids[0], assigned_cell)]),
        );
        assert!(editor.game.tile_registry.get(tile_ids[1]).is_none());
    });
    assert_eq!(fs::read(&sprite_path).unwrap(), new_png);

    command.undo();

    with_editor(|editor| {
        assert_eq!(
            editor.game.tile_registry.get_set(set_id).unwrap().tile_ids,
            tile_ids,
        );
        assert!(editor.game.tile_registry.get(tile_ids[1]).is_some());
    });
    assert_eq!(fs::read(&sprite_path).unwrap(), old_png);
}
