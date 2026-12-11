use super::grid_sheet::{
    GridSheetExport, cell_pixels_by_grid_cell, cell_pixels_by_tile,
};
use engine_core::tiles::{
    TileDefId, TileRegion, TileSetSource, TileSourceReconciliation, reconcile_tile_source,
};
use std::collections::{BTreeMap, BTreeSet};

/// Summarizes source changes and affected Bishop tile placements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileSetRefreshPreview {
    /// Stable, changed, added, removed, and ambiguous source-cell identities.
    pub reconciliation: TileSourceReconciliation,
    /// Existing placement counts for tile IDs affected by this refresh.
    pub affected_placement_counts: BTreeMap<TileDefId, usize>,
}

/// Compares source pixels and reports the identity changes for a tile set.
pub fn preview_source_refresh(
    source: &TileSetSource,
    old_png: &[u8],
    old_regions: &[(TileDefId, TileRegion)],
    new_sheet: &GridSheetExport,
    placement_counts: &BTreeMap<TileDefId, usize>,
) -> Result<TileSetRefreshPreview, String> {
    let old_pixels = cell_pixels_by_tile(old_png, old_regions)?;
    if source
        .entry_cells
        .keys()
        .any(|tile_id| !old_pixels.contains_key(tile_id))
    {
        return Err("Existing tile source data is missing a source region".to_string());
    }
    let new_pixels = cell_pixels_by_grid_cell(new_sheet)?;
    let reconciliation = reconcile_tile_source(
        source,
        new_sheet.grid,
        &old_pixels,
        &new_pixels,
    );
    let affected_ids = reconciliation
        .changed
        .iter()
        .chain(reconciliation.removed.iter())
        .chain(reconciliation.ambiguous.keys())
        .copied()
        .collect::<BTreeSet<_>>();
    let affected_placement_counts = affected_ids
        .into_iter()
        .map(|tile_id| (tile_id, placement_counts.get(&tile_id).copied().unwrap_or(0)))
        .collect();

    Ok(TileSetRefreshPreview {
        reconciliation,
        affected_placement_counts,
    })
}
