use super::{
    SourceControlAvailability, TilemapSourceModule, refresh_preview_summary,
    source_control_availability, source_error_summary, source_path_label,
};
use crate::gui::properties::PropertyModule;
use crate::gui::properties::tilemap::TilemapPaneState;
use engine_core::ecs::SpriteId;
use engine_core::storage::resource_manifest::ResourceKey;
use engine_core::tiles::{
    GridCell, TileDefId, TileGrid, TileRegion, TileSetRefreshEntry, TileSetSource,
    TileSourceReconciliation,
};
use std::collections::{BTreeMap, BTreeSet};

fn grid(margin_x: u32) -> TileGrid {
    TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    }
}

#[test]
fn tilemap_source_module_uses_aseprite_import_title() {
    let module = TilemapSourceModule::new();

    assert_eq!(module.title(), "Aseprite Import");
}

#[test]
fn tilemap_source_controls_are_import_only_when_unlinked_and_all_available_when_linked() {
    assert_eq!(
        source_control_availability(false),
        SourceControlAvailability {
            import: true,
            open_source: false,
            refresh_tiles: false,
        },
    );
    assert_eq!(
        source_control_availability(true),
        SourceControlAvailability {
            import: true,
            open_source: true,
            refresh_tiles: true,
        },
    );
}

#[test]
fn tilemap_source_module_shows_source_filename_and_error_summary() {
    let source = TileSetSource {
        source_path: ResourceKey::from_wire("assets/tile_sources/tiles.aseprite")
            .expect("source path should be valid"),
        grid: grid(0),
        entry_cells: BTreeMap::new(),
    };
    let preview = crate::tilemap::aseprite_import::refresh::TileSetRefreshPreview {
        reconciliation: TileSourceReconciliation {
            added: BTreeSet::from([GridCell { column: 0, row: 0 }]),
            changed: BTreeSet::from([TileDefId(1)]),
            removed: BTreeSet::from([TileDefId(2)]),
            ambiguous: BTreeMap::from([(
                TileDefId(3),
                BTreeSet::from([GridCell { column: 1, row: 0 }, GridCell { column: 2, row: 0 }]),
            )]),
            ..TileSourceReconciliation::default()
        },
        affected_placement_counts: BTreeMap::from([(TileDefId(1), 2), (TileDefId(2), 3)]),
    };

    assert_eq!(source_path_label(&source), "tiles");
    assert_eq!(
        refresh_preview_summary(&preview),
        "Added 1 · Changed 1 · Removed 1 · Unresolved 2 · Placements 5",
    );
    assert_eq!(source_error_summary("Aseprite is unavailable"), "Source error: Aseprite is unavailable");
}

#[test]
fn tilemap_source_module_when_refresh_keeps_tile_ids_then_preserves_palette_selection() {
    let mut registry = engine_core::tiles::TileRegistry::default();
    let old_grid = grid(0);
    let set_id = registry
        .create_grid_set("Source set".to_string(), SpriteId(1), old_grid, 16, 8)
        .expect("old source should fit the grid");
    let tile_ids = registry.get_set(set_id).unwrap().tile_ids.clone();
    let source_path = ResourceKey::from_wire("assets/tile_sources/tiles.aseprite")
        .expect("source path should be valid");
    registry
        .replace_set_source(
            set_id,
            Some(TileSetSource {
                source_path: source_path.clone(),
                grid: old_grid,
                entry_cells: BTreeMap::from([
                    (tile_ids[0], GridCell { column: 0, row: 0 }),
                    (tile_ids[1], GridCell { column: 1, row: 0 }),
                ]),
            }),
        )
        .expect("source metadata should be set");
    let mut state = TilemapPaneState {
        selected_set_id: Some(set_id),
        selected_tile_id: Some(tile_ids[1]),
        brush_tile_id: Some(tile_ids[0]),
        ..TilemapPaneState::default()
    };
    registry
        .replace_set_grid(
            set_id,
            grid(1),
            source_path,
            vec![
                TileSetRefreshEntry {
                    existing_tile_id: Some(tile_ids[0]),
                    cell: GridCell { column: 0, row: 0 },
                    region: TileRegion { x: 1, y: 0, width: 8, height: 8 },
                },
                TileSetRefreshEntry {
                    existing_tile_id: Some(tile_ids[1]),
                    cell: GridCell { column: 1, row: 0 },
                    region: TileRegion { x: 9, y: 0, width: 8, height: 8 },
                },
            ],
        )
        .expect("stable tile IDs should be retained");

    state.reconcile(&registry);

    assert_eq!(state.selected_set_id, Some(set_id));
    assert_eq!(state.selected_tile_id, Some(tile_ids[1]));
    assert_eq!(state.brush_tile_id, Some(tile_ids[0]));
}
