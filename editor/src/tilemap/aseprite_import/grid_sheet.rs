use engine_core::aseprite::{AsepriteCliError, run as run_aseprite};
use engine_core::storage::resource_manifest::ResourceKey;
use engine_core::tiles::{GridCell, SourceCellPixels, TileDefId, TileGrid, TileRegion};
use image::ImageFormat;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use uuid::Uuid;

/// A validated Aseprite image and its row-major grid regions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridSheetExport {
    /// Encoded PNG pixels produced by Aseprite.
    pub png_bytes: Vec<u8>,
    /// Width of the exported image in pixels.
    pub image_width: u32,
    /// Height of the exported image in pixels.
    pub image_height: u32,
    /// Grid geometry used to divide the image.
    pub grid: TileGrid,
    /// Tile regions in row-major order.
    pub regions: Vec<TileRegion>,
}

/// Exports and validates a single-frame Aseprite grid sheet.
pub fn prepare_grid_sheet(source_path: &Path, grid: TileGrid) -> Result<GridSheetExport, String> {
    prepare_grid_sheet_with_runner(source_path, grid, run_aseprite)
}

pub(super) fn prepare_grid_sheet_with_runner(
    source_path: &Path,
    grid: TileGrid,
    runner: impl FnOnce(&[&str], &Path) -> Result<(), AsepriteCliError>,
) -> Result<GridSheetExport, String> {
    validate_source_file(source_path)?;

    let staging_directory = std::env::temp_dir()
        .join(format!("bishop-aseprite-{}", Uuid::new_v4()));
    fs::create_dir(&staging_directory)
        .map_err(|error| format!("Failed to create Aseprite export folder: {error}"))?;

    let result = export_to_staging(source_path, grid, &staging_directory, runner);
    match fs::remove_dir_all(&staging_directory) {
        Ok(()) => result,
        Err(error) if result.is_ok() => {
            Err(format!("Failed to clean Aseprite export folder: {error}"))
        }
        Err(_) => result,
    }
}

fn export_to_staging(
    source_path: &Path,
    grid: TileGrid,
    staging_directory: &Path,
    runner: impl FnOnce(&[&str], &Path) -> Result<(), AsepriteCliError>,
) -> Result<GridSheetExport, String> {
    let source_argument = source_path.to_string_lossy();
    let arguments = [
        "--batch",
        "--sheet",
        "sheet.png",
        "--data",
        "sheet.json",
        "--format",
        "json-hash",
        source_argument.as_ref(),
    ];
    runner(&arguments, staging_directory).map_err(aseprite_error)?;

    let png_bytes = fs::read(staging_directory.join("sheet.png"))
        .map_err(|error| format!("Failed to read Aseprite sheet PNG: {error}"))?;
    let metadata = fs::read(staging_directory.join("sheet.json"))
        .map_err(|error| format!("Failed to read Aseprite sheet metadata: {error}"))?;
    validate_export(&png_bytes, &metadata, grid)
}

/// Validates an exported PNG, its single-frame metadata, and the requested grid.
pub fn validate_export(
    png_bytes: &[u8],
    metadata_bytes: &[u8],
    grid: TileGrid,
) -> Result<GridSheetExport, String> {
    let metadata: serde_json::Value = serde_json::from_slice(metadata_bytes)
        .map_err(|error| format!("Aseprite export metadata is malformed: {error}"))?;
    let frames = metadata
        .get("frames")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| "Aseprite export metadata has no frame object".to_string())?;
    if frames.len() != 1 {
        return Err("Aseprite source must contain exactly one frame".to_string());
    }

    let size = metadata
        .get("meta")
        .and_then(|meta| meta.get("size"))
        .ok_or_else(|| "Aseprite export metadata has no image size".to_string())?;
    let image_width = json_u32(size, "w", "image size")?;
    let image_height = json_u32(size, "h", "image size")?;
    let Some(frame) = frames.values().next() else {
        return Err("Aseprite export metadata has no frame data".to_string());
    };
    validate_single_frame(frame, image_width, image_height)?;

    let image = image::load_from_memory_with_format(png_bytes, ImageFormat::Png)
        .map_err(|error| format!("Aseprite sheet PNG is malformed: {error}"))?;
    if image.width() != image_width || image.height() != image_height {
        return Err(format!(
            "Aseprite PNG dimensions {}×{} do not match metadata {}×{}",
            image.width(),
            image.height(),
            image_width,
            image_height,
        ));
    }

    validate_axis(image_width, grid.margin_x, grid.tile_width, grid.spacing_x)?;
    validate_axis(image_height, grid.margin_y, grid.tile_height, grid.spacing_y)?;
    let regions = grid
        .regions_for_source(image_width, image_height)
        .map_err(|error| format!("Invalid Aseprite grid geometry: {error}"))?;

    Ok(GridSheetExport {
        png_bytes: png_bytes.to_vec(),
        image_width,
        image_height,
        grid,
        regions,
    })
}

pub(crate) fn validate_source_file(source_path: &Path) -> Result<(), String> {
    if !matches!(
        source_path.extension().and_then(|extension| extension.to_str()),
        Some("ase" | "aseprite")
    ) {
        return Err("Aseprite tile sets require an .ase or .aseprite source".to_string());
    }
    if !source_path.is_file() {
        return Err(format!("Aseprite source file does not exist: {}", source_path.display()));
    }
    Ok(())
}

/// Validates the Resources-relative path stored for a source file.
pub(crate) fn source_resource_key(relative_path: &Path) -> Result<ResourceKey, String> {
    ResourceKey::from_native(relative_path)
        .map_err(|error| format!("Invalid Aseprite source resource path: {error}"))
}

fn validate_single_frame(
    frame: &serde_json::Value,
    image_width: u32,
    image_height: u32,
) -> Result<(), String> {
    if frame.get("trimmed").and_then(serde_json::Value::as_bool) != Some(false) {
        return Err("Aseprite grid sheet frame must be untrimmed".to_string());
    }
    if frame.get("rotated").and_then(serde_json::Value::as_bool) != Some(false) {
        return Err("Aseprite grid sheet frame must not be rotated".to_string());
    }
    let rectangle = frame
        .get("frame")
        .ok_or_else(|| "Aseprite frame metadata has no rectangle".to_string())?;
    let x = json_u32(rectangle, "x", "frame rectangle")?;
    let y = json_u32(rectangle, "y", "frame rectangle")?;
    let width = json_u32(rectangle, "w", "frame rectangle")?;
    let height = json_u32(rectangle, "h", "frame rectangle")?;
    if x != 0 || y != 0 || width != image_width || height != image_height {
        return Err("Aseprite grid sheet frame must cover the full exported image".to_string());
    }

    let source_size = frame
        .get("sourceSize")
        .ok_or_else(|| "Aseprite frame metadata has no source size".to_string())?;
    if json_u32(source_size, "w", "source size")? != image_width
        || json_u32(source_size, "h", "source size")? != image_height
    {
        return Err("Aseprite frame source size does not match the exported image".to_string());
    }
    Ok(())
}

fn json_u32(value: &serde_json::Value, key: &str, section: &str) -> Result<u32, String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_u64)
        .and_then(|number| u32::try_from(number).ok())
        .ok_or_else(|| format!("Aseprite {section} has an invalid {key} value"))
}

fn validate_axis(size: u32, margin: u32, tile_size: u32, spacing: u32) -> Result<(), String> {
    if tile_size == 0 {
        return Err("Aseprite grid tile dimensions must be greater than zero".to_string());
    }
    let margins = margin
        .checked_mul(2)
        .ok_or_else(|| "Aseprite grid margins overflow".to_string())?;
    let usable = size
        .checked_sub(margins)
        .ok_or_else(|| "Aseprite grid margins exceed the exported image".to_string())?;
    if usable < tile_size {
        return Err("Aseprite grid does not fit the exported image".to_string());
    }
    let stride = tile_size
        .checked_add(spacing)
        .ok_or_else(|| "Aseprite grid spacing overflows".to_string())?;
    if (usable - tile_size) % stride != 0 {
        return Err("Aseprite image dimensions do not fit the requested grid".to_string());
    }
    Ok(())
}

pub(crate) fn grid_cells_for_regions(
    grid: TileGrid,
    regions: &[TileRegion],
) -> Result<Vec<GridCell>, String> {
    let stride_x = grid
        .tile_width
        .checked_add(grid.spacing_x)
        .ok_or_else(|| "Aseprite grid horizontal stride overflows".to_string())?;
    let stride_y = grid
        .tile_height
        .checked_add(grid.spacing_y)
        .ok_or_else(|| "Aseprite grid vertical stride overflows".to_string())?;
    let mut cells = Vec::with_capacity(regions.len());
    for region in regions {
        if region.width != grid.tile_width || region.height != grid.tile_height {
            return Err("Aseprite tile region does not match the grid dimensions".to_string());
        }
        let Some(x) = region.x.checked_sub(grid.margin_x) else {
            return Err("Aseprite tile region precedes its grid margin".to_string());
        };
        let Some(y) = region.y.checked_sub(grid.margin_y) else {
            return Err("Aseprite tile region precedes its grid margin".to_string());
        };
        if x % stride_x != 0 || y % stride_y != 0 {
            return Err("Aseprite tile region does not align to its grid".to_string());
        }
        cells.push(GridCell {
            column: x / stride_x,
            row: y / stride_y,
        });
    }
    Ok(cells)
}

pub(crate) fn cell_pixels_by_tile(
    png_bytes: &[u8],
    regions: &[(TileDefId, TileRegion)],
) -> Result<BTreeMap<TileDefId, SourceCellPixels>, String> {
    decode_regions(png_bytes, regions.iter().copied())
}

pub(crate) fn cell_pixels_by_grid_cell(
    sheet: &GridSheetExport,
) -> Result<BTreeMap<GridCell, SourceCellPixels>, String> {
    let cells = grid_cells_for_regions(sheet.grid, &sheet.regions)?;
    decode_regions(
        &sheet.png_bytes,
        cells.into_iter().zip(sheet.regions.iter().copied()),
    )
}

fn decode_regions<K: Ord>(
    png_bytes: &[u8],
    regions: impl IntoIterator<Item = (K, TileRegion)>,
) -> Result<BTreeMap<K, SourceCellPixels>, String> {
    let image = image::load_from_memory_with_format(png_bytes, ImageFormat::Png)
        .map_err(|error| format!("Tile source PNG is malformed: {error}"))?
        .to_rgba8();
    let image_width = image.width();
    let image_height = image.height();
    let mut pixels_by_cell = BTreeMap::new();
    for (cell, region) in regions {
        let right = region
            .x
            .checked_add(region.width)
            .ok_or_else(|| "Tile source region overflows the image width".to_string())?;
        let bottom = region
            .y
            .checked_add(region.height)
            .ok_or_else(|| "Tile source region overflows the image height".to_string())?;
        if region.width == 0 || region.height == 0 || right > image_width || bottom > image_height {
            return Err("Tile source region is outside its PNG image".to_string());
        }
        let pixels = image::imageops::crop_imm(
            &image,
            region.x,
            region.y,
            region.width,
            region.height,
        )
        .to_image()
        .into_raw();
        pixels_by_cell.insert(
            cell,
            SourceCellPixels {
                width: region.width,
                height: region.height,
                rgba: pixels,
            },
        );
    }
    Ok(pixels_by_cell)
}

fn aseprite_error(error: AsepriteCliError) -> String {
    match error {
        AsepriteCliError::ExecutableNotFound => {
            "Aseprite CLI was not found; install Aseprite or add it to PATH".to_string()
        }
        AsepriteCliError::CommandFailed(stderr) => {
            format!("Aseprite grid-sheet export failed: {stderr}")
        }
    }
}
