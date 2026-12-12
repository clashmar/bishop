use crate::storage::resource_manifest::ResourceKey;
use crate::tiles::{TileDefId, TileGrid, TileRegion};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Identifies a cell in an imported grid sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct GridCell {
    /// Zero-based column in the source grid.
    pub column: u32,
    /// Zero-based row in the source grid.
    pub row: u32,
}

/// Records the source layout and cell identity of an imported tile set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileSetSource {
    /// Canonical path relative to the game's Resources directory.
    pub source_path: ResourceKey,
    /// Grid geometry used to split the source image.
    pub grid: TileGrid,
    /// Source cell for each tile definition in the set.
    pub entry_cells: BTreeMap<TileDefId, GridCell>,
}

/// One tile entry in a replacement grid for an existing tile set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileSetRefreshEntry {
    /// Existing definition ID to preserve, or `None` for a newly added cell.
    pub existing_tile_id: Option<TileDefId>,
    /// Cell associated with the entry in the refreshed source.
    pub cell: GridCell,
    /// Pixel region associated with the entry in the refreshed sheet.
    pub region: TileRegion,
}

/// Decoded pixels and dimensions for one source-grid cell.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceCellPixels {
    /// Cell width in pixels.
    pub width: u32,
    /// Cell height in pixels.
    pub height: u32,
    /// Row-major RGBA8 pixel data.
    pub rgba: Vec<u8>,
}

/// Deterministic identity changes found while comparing two source grids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileSourceReconciliation {
    /// Existing IDs matched to cells in the new source.
    pub matches: BTreeMap<TileDefId, GridCell>,
    /// Matched IDs whose source pixels changed.
    pub changed: BTreeSet<TileDefId>,
    /// New cells with no automatic identity match.
    pub added: BTreeSet<GridCell>,
    /// Existing IDs with no candidate cell in the new source.
    pub removed: BTreeSet<TileDefId>,
    /// Existing IDs whose identical pixel content matches multiple candidates.
    pub ambiguous: BTreeMap<TileDefId, BTreeSet<GridCell>>,
}

impl TileSourceReconciliation {
    /// Returns existing IDs that require an explicit refresh choice.
    pub fn unresolved_ids(&self) -> BTreeSet<TileDefId> {
        self.removed
            .iter()
            .chain(self.ambiguous.keys())
            .copied()
            .collect()
    }
}

/// Matches source cells by coordinates or by unique exact pixels.
pub fn reconcile_tile_source(
    old_source: &TileSetSource,
    new_grid: TileGrid,
    old_pixels: &BTreeMap<TileDefId, SourceCellPixels>,
    new_pixels: &BTreeMap<GridCell, SourceCellPixels>,
) -> TileSourceReconciliation {
    if old_source.grid == new_grid {
        return reconcile_by_cell(old_source, old_pixels, new_pixels);
    }
    reconcile_by_pixels(old_source, old_pixels, new_pixels)
}

fn reconcile_by_cell(
    old_source: &TileSetSource,
    old_pixels: &BTreeMap<TileDefId, SourceCellPixels>,
    new_pixels: &BTreeMap<GridCell, SourceCellPixels>,
) -> TileSourceReconciliation {
    let mut ids_by_cell = BTreeMap::<GridCell, Vec<TileDefId>>::new();
    for (&tile_id, &cell) in &old_source.entry_cells {
        ids_by_cell.entry(cell).or_default().push(tile_id);
    }

    let mut result = TileSourceReconciliation::default();
    for (&cell, pixels) in new_pixels {
        match ids_by_cell.get(&cell) {
            Some(tile_ids) if tile_ids.len() == 1 => {
                let tile_id = tile_ids[0];
                result.matches.insert(tile_id, cell);
                if old_pixels.get(&tile_id) != Some(pixels) {
                    result.changed.insert(tile_id);
                }
            }
            Some(tile_ids) => {
                let candidates = BTreeSet::from([cell]);
                for tile_id in tile_ids {
                    result.ambiguous.insert(*tile_id, candidates.clone());
                }
            }
            None => {
                result.added.insert(cell);
            }
        }
    }

    for tile_id in old_source.entry_cells.keys() {
        if !result.matches.contains_key(tile_id) && !result.ambiguous.contains_key(tile_id) {
            result.removed.insert(*tile_id);
        }
    }
    result
}

fn reconcile_by_pixels(
    old_source: &TileSetSource,
    old_pixels: &BTreeMap<TileDefId, SourceCellPixels>,
    new_pixels: &BTreeMap<GridCell, SourceCellPixels>,
) -> TileSourceReconciliation {
    let mut old_by_pixels = BTreeMap::<SourceCellPixels, Vec<TileDefId>>::new();
    for tile_id in old_source.entry_cells.keys() {
        if let Some(pixels) = old_pixels.get(tile_id) {
            old_by_pixels.entry(pixels.clone()).or_default().push(*tile_id);
        }
    }
    let mut new_by_pixels = BTreeMap::<SourceCellPixels, Vec<GridCell>>::new();
    for (&cell, pixels) in new_pixels {
        new_by_pixels.entry(pixels.clone()).or_default().push(cell);
    }

    let mut result = TileSourceReconciliation::default();
    let mut matched_cells = BTreeSet::new();
    let mut ambiguous_cells = BTreeSet::new();
    for (pixels, tile_ids) in &old_by_pixels {
        let Some(cells) = new_by_pixels.get(pixels) else {
            continue;
        };
        if tile_ids.len() == 1 && cells.len() == 1 {
            result.matches.insert(tile_ids[0], cells[0]);
            matched_cells.insert(cells[0]);
        } else {
            let candidates = cells.iter().copied().collect::<BTreeSet<_>>();
            for tile_id in tile_ids {
                result.ambiguous.insert(*tile_id, candidates.clone());
            }
            ambiguous_cells.extend(cells.iter().copied());
        }
    }

    for tile_id in old_source.entry_cells.keys() {
        if !result.matches.contains_key(tile_id) && !result.ambiguous.contains_key(tile_id) {
            result.removed.insert(*tile_id);
        }
    }
    for cell in new_pixels.keys() {
        if !matched_cells.contains(cell) && !ambiguous_cells.contains(cell) {
            result.added.insert(*cell);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{GridCell, TileSetSource};
    use crate::storage::resource_manifest::ResourceKey;
    use crate::tiles::{
        SourceCellPixels, TileDefId, TileGrid, reconcile_tile_source,
    };
    use std::collections::{BTreeMap, BTreeSet};

    fn grid(tile_width: u32, tile_height: u32) -> TileGrid {
        TileGrid {
            tile_width,
            tile_height,
            margin_x: 0,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        }
    }

    fn pixels(value: u8, width: u32, height: u32) -> SourceCellPixels {
        SourceCellPixels {
            width,
            height,
            rgba: vec![value; width as usize * height as usize * 4],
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

    fn cell(column: u32, row: u32) -> GridCell {
        GridCell { column, row }
    }

    #[test]
    fn tile_source_refresh_when_cells_are_unchanged_then_retains_ids() {
        let id = TileDefId(1);
        let old_source = source(grid(8, 8), &[(id, cell(0, 0))]);
        let old_pixels = BTreeMap::from([(id, pixels(4, 8, 8))]);
        let new_pixels = BTreeMap::from([(cell(0, 0), pixels(4, 8, 8))]);

        let result = reconcile_tile_source(&old_source, grid(8, 8), &old_pixels, &new_pixels);

        assert_eq!(result.matches, BTreeMap::from([(id, cell(0, 0))]));
        assert!(result.changed.is_empty());
        assert!(result.added.is_empty());
        assert!(result.removed.is_empty());
        assert!(result.ambiguous.is_empty());
    }

    #[test]
    fn tile_source_refresh_when_pixels_change_at_same_cell_then_retains_id_as_changed() {
        let id = TileDefId(1);
        let old_source = source(grid(8, 8), &[(id, cell(0, 0))]);
        let old_pixels = BTreeMap::from([(id, pixels(4, 8, 8))]);
        let new_pixels = BTreeMap::from([(cell(0, 0), pixels(9, 8, 8))]);

        let result = reconcile_tile_source(&old_source, grid(8, 8), &old_pixels, &new_pixels);

        assert_eq!(result.matches, BTreeMap::from([(id, cell(0, 0))]));
        assert_eq!(result.changed, BTreeSet::from([id]));
    }

    #[test]
    fn tile_source_refresh_when_cells_are_added_or_removed_then_reports_both() {
        let retained = TileDefId(1);
        let removed = TileDefId(2);
        let old_source = source(
            grid(8, 8),
            &[(retained, cell(0, 0)), (removed, cell(1, 0))],
        );
        let old_pixels = BTreeMap::from([
            (retained, pixels(4, 8, 8)),
            (removed, pixels(7, 8, 8)),
        ]);
        let new_pixels = BTreeMap::from([
            (cell(0, 0), pixels(4, 8, 8)),
            (cell(0, 1), pixels(8, 8, 8)),
        ]);

        let result = reconcile_tile_source(&old_source, grid(8, 8), &old_pixels, &new_pixels);

        assert_eq!(result.matches, BTreeMap::from([(retained, cell(0, 0))]));
        assert_eq!(result.added, BTreeSet::from([cell(0, 1)]));
        assert_eq!(result.removed, BTreeSet::from([removed]));
    }

    #[test]
    fn tile_source_refresh_when_grid_changes_then_matches_unique_exact_pixels() {
        let first = TileDefId(1);
        let second = TileDefId(2);
        let old_source = source(
            grid(8, 8),
            &[(first, cell(0, 0)), (second, cell(1, 0))],
        );
        let old_pixels = BTreeMap::from([
            (first, pixels(4, 8, 8)),
            (second, pixels(7, 8, 8)),
        ]);
        let new_pixels = BTreeMap::from([
            (cell(0, 0), pixels(7, 8, 8)),
            (cell(0, 1), pixels(4, 8, 8)),
        ]);

        let new_grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 1,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };
        let result = reconcile_tile_source(&old_source, new_grid, &old_pixels, &new_pixels);

        assert_eq!(
            result.matches,
            BTreeMap::from([(first, cell(0, 1)), (second, cell(0, 0))]),
        );
        assert!(result.changed.is_empty());
        assert!(result.added.is_empty());
        assert!(result.removed.is_empty());
    }

    #[test]
    fn tile_source_refresh_when_grid_changes_then_requires_matching_pixel_dimensions() {
        let id = TileDefId(1);
        let old_source = source(grid(8, 8), &[(id, cell(0, 0))]);
        let old_pixels = BTreeMap::from([(id, pixels(4, 8, 8))]);
        let new_pixels = BTreeMap::from([(cell(0, 0), pixels(4, 16, 8))]);

        let result = reconcile_tile_source(&old_source, grid(16, 8), &old_pixels, &new_pixels);

        assert!(result.matches.is_empty());
        assert_eq!(result.removed, BTreeSet::from([id]));
        assert_eq!(result.added, BTreeSet::from([cell(0, 0)]));
    }

    #[test]
    fn tile_source_refresh_when_content_matches_are_ambiguous_then_does_not_assign_ids() {
        let first = TileDefId(1);
        let second = TileDefId(2);
        let old_source = source(
            grid(8, 8),
            &[(first, cell(0, 0)), (second, cell(1, 0))],
        );
        let old_pixels = BTreeMap::from([
            (first, pixels(4, 8, 8)),
            (second, pixels(4, 8, 8)),
        ]);
        let new_cell = cell(0, 0);
        let new_grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 1,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };
        let new_pixels = BTreeMap::from([(new_cell, pixels(4, 8, 8))]);

        let result = reconcile_tile_source(&old_source, new_grid, &old_pixels, &new_pixels);

        assert!(result.matches.is_empty());
        assert_eq!(result.removed, BTreeSet::new());
        assert_eq!(result.ambiguous.len(), 2);
        assert!(result.ambiguous.values().all(|cells| cells.contains(&new_cell)));
    }
}
