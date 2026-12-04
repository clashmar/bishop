use crate::storage::resource_manifest::ResourceKey;
use crate::tiles::{GridCell, TileDefId, TileGrid, TileSetSource};
use std::collections::BTreeMap;
use std::io;

/// Builds a two-column source record for tile registry persistence tests.
pub(crate) fn two_column_grid_source(
    grid: TileGrid,
    tile_ids: &[TileDefId],
) -> io::Result<TileSetSource> {
    let source_path = ResourceKey::from_wire("assets/tile_sources/ground.aseprite")?;
    let entry_cells = tile_ids
        .iter()
        .copied()
        .enumerate()
        .map(|(index, tile_id)| {
            (
                tile_id,
                GridCell {
                    column: (index % 2) as u32,
                    row: (index / 2) as u32,
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    Ok(TileSetSource {
        source_path,
        grid,
        entry_cells,
    })
}
