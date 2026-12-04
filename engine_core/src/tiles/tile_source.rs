use crate::storage::resource_manifest::ResourceKey;
use crate::tiles::{TileDefId, TileGrid};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
