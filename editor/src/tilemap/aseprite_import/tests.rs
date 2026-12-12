use super::grid_sheet::{
    GridSheetExport, prepare_grid_sheet_with_runner, source_resource_key, validate_export,
};
use super::refresh::preview_source_refresh;
use engine_core::aseprite::AsepriteCliError;
use engine_core::storage::resource_manifest::ResourceKey;
use engine_core::tiles::{GridCell, TileDefId, TileGrid, TileRegion, TileSetSource};
use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;

fn grid(
    tile_width: u32,
    tile_height: u32,
    margin_x: u32,
    margin_y: u32,
    spacing_x: u32,
    spacing_y: u32,
) -> TileGrid {
    TileGrid {
        tile_width,
        tile_height,
        margin_x,
        margin_y,
        spacing_x,
        spacing_y,
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let pixels = (0..height)
        .flat_map(|y| {
            (0..width).flat_map(move |x| [x as u8, y as u8, x.wrapping_add(y) as u8, 255])
        })
        .collect::<Vec<_>>();
    let mut bytes = Cursor::new(Vec::new());
    let result = PngEncoder::new(&mut bytes).write_image(
        &pixels,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    );
    if let Err(error) = result {
        panic!("test PNG should encode: {error}");
    }
    bytes.into_inner()
}

fn solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let pixels = (0..width * height)
        .flat_map(|_| color)
        .collect::<Vec<_>>();
    let mut bytes = Cursor::new(Vec::new());
    let result = PngEncoder::new(&mut bytes).write_image(
        &pixels,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    );
    if let Err(error) = result {
        panic!("test PNG should encode: {error}");
    }
    bytes.into_inner()
}

fn metadata(width: u32, height: u32, frame_count: usize) -> Vec<u8> {
    let frame = format!(
        "{{\"frame\":{{\"x\":0,\"y\":0,\"w\":{width},\"h\":{height}}},\
         \"rotated\":false,\"trimmed\":false,\"sourceSize\":{{\"w\":{width},\"h\":{height}}}}}"
    );
    let frames = (0..frame_count)
        .map(|index| format!("\"frame{index}.aseprite\":{frame}"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"frames\":{{{frames}}},\"meta\":{{\"size\":{{\"w\":{width},\"h\":{height}}}}}}}"
    )
    .into_bytes()
}

fn valid_export(width: u32, height: u32, grid: TileGrid) -> GridSheetExport {
    let result = validate_export(&png(width, height), &metadata(width, height, 1), grid);
    match result {
        Ok(sheet) => sheet,
        Err(error) => panic!("valid Aseprite grid export should be accepted: {error}"),
    }
}

fn source(grid: TileGrid, entries: &[(TileDefId, GridCell)]) -> TileSetSource {
    TileSetSource {
        source_path: ResourceKey::from_wire("assets/tile_sources/tiles.aseprite")
            .expect("valid source key should parse"),
        grid,
        entry_cells: entries.iter().copied().collect(),
    }
}

fn export(png_bytes: &[u8], width: u32, height: u32, grid: TileGrid) -> GridSheetExport {
    match validate_export(png_bytes, &metadata(width, height, 1), grid) {
        Ok(sheet) => sheet,
        Err(error) => panic!("valid source export should be accepted: {error}"),
    }
}

#[test]
fn aseprite_tileset_import_accepts_zero_margin_grid_in_row_major_order() {
    let sheet = valid_export(16, 16, grid(8, 8, 0, 0, 0, 0));

    assert_eq!(sheet.image_width, 16);
    assert_eq!(sheet.image_height, 16);
    assert_eq!(
        sheet.regions,
        [
            TileRegion { x: 0, y: 0, width: 8, height: 8 },
            TileRegion { x: 8, y: 0, width: 8, height: 8 },
            TileRegion { x: 0, y: 8, width: 8, height: 8 },
            TileRegion { x: 8, y: 8, width: 8, height: 8 },
        ],
    );
}

#[test]
fn aseprite_tileset_import_preserves_exported_pixels_and_dimensions() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "src/tilemap/aseprite_import/fixtures/grid_sheet.aseprite",
    );
    let expected_png = png(16, 16);
    let expected_metadata = metadata(16, 16, 1);
    let result = prepare_grid_sheet_with_runner(
        &source,
        grid(8, 8, 0, 0, 0, 0),
        |arguments, directory| {
            assert_eq!(arguments[0], "--batch");
            assert_eq!(arguments[1], "--sheet");
            fs::write(directory.join("sheet.png"), &expected_png)
                .map_err(|error| AsepriteCliError::CommandFailed(error.to_string()))?;
            fs::write(directory.join("sheet.json"), &expected_metadata)
                .map_err(|error| AsepriteCliError::CommandFailed(error.to_string()))?;
            Ok(())
        },
    );
    let sheet = match result {
        Ok(sheet) => sheet,
        Err(error) => panic!("valid fixture export should be accepted: {error}"),
    };
    let decoded = image::load_from_memory(&sheet.png_bytes)
        .unwrap_or_else(|error| panic!("exported pixels should decode: {error}"))
        .to_rgba8();

    assert_eq!((sheet.image_width, sheet.image_height), (16, 16));
    assert_eq!(sheet.png_bytes, expected_png);
    assert_eq!(decoded.get_pixel(8, 0).0, [8, 0, 8, 255]);
    assert_eq!(decoded.get_pixel(0, 8).0, [0, 8, 8, 255]);
}

#[test]
fn aseprite_tileset_import_accepts_nonzero_margin_and_spacing() {
    let sheet = valid_export(21, 24, grid(8, 8, 2, 3, 1, 2));

    assert_eq!(
        sheet.regions,
        [
            TileRegion { x: 2, y: 3, width: 8, height: 8 },
            TileRegion { x: 11, y: 3, width: 8, height: 8 },
            TileRegion { x: 2, y: 13, width: 8, height: 8 },
            TileRegion { x: 11, y: 13, width: 8, height: 8 },
        ],
    );
}

#[test]
fn aseprite_tileset_import_rejects_dimensions_that_do_not_fit_grid() {
    let result = validate_export(
        &png(17, 16),
        &metadata(17, 16, 1),
        grid(8, 8, 0, 0, 0, 0),
    );

    assert!(result.is_err());
}

#[test]
fn aseprite_tileset_import_rejects_multiple_frames() {
    let result = validate_export(&png(16, 16), &metadata(16, 16, 2), grid(8, 8, 0, 0, 0, 0));

    assert!(result.is_err());
}

#[test]
fn aseprite_tileset_import_rejects_malformed_export() {
    let malformed_json = validate_export(&png(16, 16), b"{", grid(8, 8, 0, 0, 0, 0));
    let malformed_png = validate_export(
        b"not a PNG",
        &metadata(16, 16, 1),
        grid(8, 8, 0, 0, 0, 0),
    );

    assert!(malformed_json.is_err());
    assert!(malformed_png.is_err());
}

#[test]
fn aseprite_tileset_import_rejects_resource_path_escape() {
    let result = source_resource_key(Path::new("assets/tile_sources/../../outside.aseprite"));

    assert!(result.is_err());
}

#[test]
fn aseprite_tileset_import_returns_cli_export_failure() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "src/tilemap/aseprite_import/fixtures/grid_sheet.aseprite",
    );
    let result = prepare_grid_sheet_with_runner(
        &source,
        grid(8, 8, 0, 0, 0, 0),
        |_args, _directory| Err(AsepriteCliError::CommandFailed("export failed".to_string())),
    );

    let Err(error) = result else {
        panic!("Aseprite CLI failure should be reported");
    };
    assert!(error.contains("export failed"));
}

#[test]
fn aseprite_tileset_import_refresh_when_source_is_missing_then_fails_before_export() {
    let directory = tempfile::tempdir().expect("temporary directory should be created");
    let source = directory.path().join("missing.aseprite");
    let result = prepare_grid_sheet_with_runner(
        &source,
        grid(8, 8, 0, 0, 0, 0),
        |_arguments, _staging| panic!("missing source should not invoke Aseprite"),
    );

    let Err(error) = result else {
        panic!("missing Aseprite source should be reported");
    };
    assert!(error.contains("does not exist"));
}

#[test]
fn aseprite_tileset_import_refresh_when_cli_export_fails_then_does_not_produce_sheet() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "src/tilemap/aseprite_import/fixtures/grid_sheet.aseprite",
    );
    let result = prepare_grid_sheet_with_runner(
        &source,
        grid(8, 8, 0, 0, 0, 0),
        |_arguments, _staging| Err(AsepriteCliError::CommandFailed("refresh export failed".to_string())),
    );

    let Err(error) = result else {
        panic!("Aseprite export failure should stop refresh preparation");
    };
    assert!(error.contains("refresh export failed"));
}

#[test]
fn aseprite_tileset_import_refresh_preview_when_source_is_unchanged_then_reports_no_changes() {
    let tile_id = TileDefId(1);
    let source_grid = grid(8, 8, 0, 0, 0, 0);
    let source = source(source_grid, &[(tile_id, GridCell { column: 0, row: 0 })]);
    let old_png = solid_png(8, 8, [1, 2, 3, 255]);
    let new_sheet = export(&old_png, 8, 8, source_grid);
    let regions = [(tile_id, TileRegion { x: 0, y: 0, width: 8, height: 8 })];

    let preview = preview_source_refresh(
        &source,
        &old_png,
        &regions,
        &new_sheet,
        &BTreeMap::from([(tile_id, 4)]),
    );

    let preview = match preview {
        Ok(preview) => preview,
        Err(error) => panic!("unchanged source should produce a preview: {error}"),
    };
    assert_eq!(preview.reconciliation.matches[&tile_id], GridCell { column: 0, row: 0 });
    assert!(preview.reconciliation.changed.is_empty());
    assert!(preview.reconciliation.unresolved_ids().is_empty());
    assert!(preview.affected_placement_counts.is_empty());
}

#[test]
fn aseprite_tileset_import_refresh_preview_when_pixels_change_then_counts_affected_placements() {
    let tile_id = TileDefId(1);
    let source_grid = grid(8, 8, 0, 0, 0, 0);
    let source = source(source_grid, &[(tile_id, GridCell { column: 0, row: 0 })]);
    let old_png = solid_png(8, 8, [1, 2, 3, 255]);
    let new_png = solid_png(8, 8, [9, 8, 7, 255]);
    let new_sheet = export(&new_png, 8, 8, source_grid);
    let regions = [(tile_id, TileRegion { x: 0, y: 0, width: 8, height: 8 })];

    let preview = preview_source_refresh(
        &source,
        &old_png,
        &regions,
        &new_sheet,
        &BTreeMap::from([(tile_id, 3)]),
    );

    let Ok(preview) = preview else {
        panic!("changed source should produce a preview");
    };
    assert!(preview.reconciliation.changed.contains(&tile_id));
    assert_eq!(preview.affected_placement_counts, BTreeMap::from([(tile_id, 3)]));
}

#[test]
fn aseprite_tileset_import_refresh_preview_when_cells_change_then_reports_additions_and_removals() {
    let retained = TileDefId(1);
    let removed = TileDefId(2);
    let source_grid = grid(8, 8, 0, 0, 0, 0);
    let source = source(
        source_grid,
        &[
            (retained, GridCell { column: 0, row: 0 }),
            (removed, GridCell { column: 0, row: 1 }),
        ],
    );
    let old_png = png(8, 16);
    let new_png = png(16, 8);
    let new_sheet = export(&new_png, 16, 8, source_grid);
    let regions = [
        (retained, TileRegion { x: 0, y: 0, width: 8, height: 8 }),
        (removed, TileRegion { x: 0, y: 8, width: 8, height: 8 }),
    ];

    let preview = preview_source_refresh(
        &source,
        &old_png,
        &regions,
        &new_sheet,
        &BTreeMap::from([(retained, 0), (removed, 2)]),
    );

    let Ok(preview) = preview else {
        panic!("changed source geometry should produce a preview");
    };
    assert!(preview.reconciliation.removed.contains(&removed));
    assert!(preview
        .reconciliation
        .added
        .contains(&GridCell { column: 1, row: 0 }));
    assert_eq!(preview.affected_placement_counts, BTreeMap::from([(removed, 2)]));
}
