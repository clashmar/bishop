use crate::ecs::SpriteId;
use crate::tiles::{TileDefId, TileSetSource};
use bishop::prelude::Rect;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};

/// Identifies a tile set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct TileSetId(pub usize);

/// Describes the pixel-grid layout used to split a sprite sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileGrid {
    /// Width of one tile in source pixels.
    pub tile_width: u32,
    /// Height of one tile in source pixels.
    pub tile_height: u32,
    /// Horizontal outer margin in source pixels.
    pub margin_x: u32,
    /// Vertical outer margin in source pixels.
    pub margin_y: u32,
    /// Horizontal gap between tiles in source pixels.
    pub spacing_x: u32,
    /// Vertical gap between tiles in source pixels.
    pub spacing_y: u32,
}

/// A pixel rectangle within a tile-set source image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileRegion {
    /// Left edge in source pixels.
    pub x: u32,
    /// Top edge in source pixels.
    pub y: u32,
    /// Region width in source pixels.
    pub width: u32,
    /// Region height in source pixels.
    pub height: u32,
}

impl TileRegion {
    /// Converts the pixel region to the renderer's source rectangle.
    pub fn to_source_rect(self) -> Rect {
        Rect::new(self.x as f32, self.y as f32, self.width as f32, self.height as f32)
    }
}

/// Stores the authored name and ordered entries of a tile set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TileSet {
    /// Unique identifier for the set.
    pub id: TileSetId,
    /// User-facing set name.
    pub name: String,
    /// Sprite asset used by the set's entries.
    pub sprite_id: SpriteId,
    /// Grid geometry used to create the entries.
    pub grid: TileGrid,
    /// Tile definitions in palette order.
    pub tile_ids: Vec<TileDefId>,
    /// Source file and cell identities when this set was imported.
    pub source: Option<TileSetSource>,
    regions: BTreeMap<TileDefId, TileRegion>,
}

/// Describes why a tile grid cannot be applied to a source image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileGridError {
    /// The requested tile width or height is zero.
    EmptyTile,
    /// No complete tile fits inside the source margins.
    NoTiles,
    /// Grid arithmetic exceeds the supported dimensions.
    Overflow,
    /// The source would require more regions than can be allocated.
    TooManyTiles,
}

impl Display for TileGridError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::EmptyTile => "tile dimensions must be greater than zero",
            Self::NoTiles => "source image does not contain a complete tile inside its margins",
            Self::Overflow => "tile grid dimensions overflow",
            Self::TooManyTiles => "tile grid contains too many entries to allocate",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for TileGridError {}

impl TileGrid {
    /// Returns row-major tile regions that fit within the source image.
    pub fn regions_for_source(
        self,
        source_width: u32,
        source_height: u32,
    ) -> Result<Vec<TileRegion>, TileGridError> {
        if self.tile_width == 0 || self.tile_height == 0 {
            return Err(TileGridError::EmptyTile);
        }

        let columns = Self::axis_count(source_width, self.margin_x, self.tile_width, self.spacing_x)?;
        let rows = Self::axis_count(source_height, self.margin_y, self.tile_height, self.spacing_y)?;
        let capacity = usize::try_from(columns)
            .ok()
            .and_then(|columns| usize::try_from(rows).ok().and_then(|rows| columns.checked_mul(rows)))
            .ok_or(TileGridError::Overflow)?;
        let mut regions = Vec::new();
        regions.try_reserve_exact(capacity).map_err(|_| TileGridError::TooManyTiles)?;

        let column_stride = self.tile_width.checked_add(self.spacing_x).ok_or(TileGridError::Overflow)?;
        let row_stride = self.tile_height.checked_add(self.spacing_y).ok_or(TileGridError::Overflow)?;
        for row in 0..rows {
            for column in 0..columns {
                let x = column
                    .checked_mul(column_stride)
                    .and_then(|offset| offset.checked_add(self.margin_x))
                    .ok_or(TileGridError::Overflow)?;
                let y = row
                    .checked_mul(row_stride)
                    .and_then(|offset| offset.checked_add(self.margin_y))
                    .ok_or(TileGridError::Overflow)?;
                regions.push(TileRegion {
                    x,
                    y,
                    width: self.tile_width,
                    height: self.tile_height,
                });
            }
        }
        Ok(regions)
    }

    fn axis_count(
        source_size: u32,
        margin: u32,
        tile_size: u32,
        spacing: u32,
    ) -> Result<u32, TileGridError> {
        let total_margin = margin.checked_mul(2).ok_or(TileGridError::Overflow)?;
        let usable_size = source_size.checked_sub(total_margin).ok_or(TileGridError::NoTiles)?;
        if usable_size < tile_size {
            return Err(TileGridError::NoTiles);
        }
        let stride = tile_size.checked_add(spacing).ok_or(TileGridError::Overflow)?;
        let remaining = usable_size.checked_sub(tile_size).ok_or(TileGridError::NoTiles)?;
        Ok(remaining / stride + 1)
    }
}

impl TileSet {
    pub(crate) fn new(
        id: TileSetId,
        name: String,
        sprite_id: SpriteId,
        grid: TileGrid,
        tile_ids: Vec<TileDefId>,
        regions: Vec<TileRegion>,
    ) -> Self {
        let regions = tile_ids.iter().copied().zip(regions).collect();
        Self { id, name, sprite_id, grid, tile_ids, source: None, regions }
    }

    /// Returns the source rectangle for a tile entry in this set.
    pub fn region_for(&self, tile_id: TileDefId) -> Option<TileRegion> {
        self.regions.get(&tile_id).copied()
    }

    pub(crate) fn replace_grid(
        &mut self,
        grid: TileGrid,
        tile_ids: Vec<TileDefId>,
        regions: Vec<TileRegion>,
        source: TileSetSource,
    ) {
        self.grid = grid;
        self.regions = tile_ids.iter().copied().zip(regions).collect();
        self.tile_ids = tile_ids;
        self.source = Some(source);
    }

    pub(crate) fn remove_tile(&mut self, tile_id: TileDefId) {
        self.tile_ids.retain(|id| *id != tile_id);
        self.regions.remove(&tile_id);
    }
}

#[cfg(test)]
mod tests {
    use crate::ecs::SpriteId;
    use crate::tiles::test_utils::two_column_grid_source;
    use crate::tiles::{TileGrid, TileRegion, TileRegistry};

    fn single_cell_grid() -> TileGrid {
        TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 0,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        }
    }

    #[test]
    fn grid_regions_when_margin_and_spacing_are_set_then_regions_match_source_cells() {
        let grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 2,
            margin_y: 3,
            spacing_x: 1,
            spacing_y: 2,
        };

        let Ok(regions) = grid.regions_for_source(21, 24) else {
            panic!("valid grid should produce source regions");
        };

        assert_eq!(regions.len(), 4);
        assert_eq!(regions[0], TileRegion { x: 2, y: 3, width: 8, height: 8 });
        assert_eq!(regions[1], TileRegion { x: 11, y: 3, width: 8, height: 8 });
        assert_eq!(regions[2], TileRegion { x: 2, y: 13, width: 8, height: 8 });
        assert_eq!(regions[3], TileRegion { x: 11, y: 13, width: 8, height: 8 });
    }

    #[test]
    fn grid_regions_when_geometry_is_invalid_then_returns_error() {
        let zero_width = TileGrid {
            tile_width: 0,
            tile_height: 8,
            margin_x: 0,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };

        assert!(zero_width.regions_for_source(16, 16).is_err());

        let grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 2,
            margin_y: 2,
            spacing_x: u32::MAX,
            spacing_y: 0,
        };

        assert!(grid.regions_for_source(21, 16).is_err());
        assert!(grid.regions_for_source(11, 16).is_err());
    }

    #[test]
    fn tile_registry_when_definition_is_resolved_then_returns_owning_set() {
        let mut registry = TileRegistry::default();
        let grid = single_cell_grid();
        let Ok(set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(1), grid, 8, 8) else {
            panic!("grid set should be created");
        };
        let Some(set) = registry.get_set(set_id) else {
            panic!("set should be present");
        };
        let Some(tile_id) = set.tile_ids.first().copied() else {
            panic!("set should contain a tile");
        };

        let Some(owning_set) = registry.set_for_definition(tile_id) else {
            panic!("tile should resolve to its owning set");
        };

        assert_eq!(owning_set.id, set_id);
        assert_eq!(owning_set.region_for(tile_id), Some(TileRegion { x: 0, y: 0, width: 8, height: 8 }));
    }

    #[test]
    fn tile_registry_when_definition_is_removed_then_set_membership_is_cleared() {
        let mut registry = TileRegistry::default();
        let grid = single_cell_grid();
        let Ok(set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(1), grid, 16, 8) else {
            panic!("grid set should be created");
        };
        let Some(tile_id) = registry.get_set(set_id).and_then(|set| set.tile_ids.first().copied()) else {
            panic!("set should contain tile entries");
        };

        assert!(registry.remove(tile_id).is_some());

        assert!(registry.set_for_definition(tile_id).is_none());
        let Some(set) = registry.get_set(set_id) else {
            panic!("set should remain present");
        };
        assert!(!set.tile_ids.contains(&tile_id));
        assert!(set.region_for(tile_id).is_none());
    }

    #[test]
    fn tile_registry_when_multiple_sets_are_created_then_tile_ids_are_unique() {
        let mut registry = TileRegistry::default();
        let grid = single_cell_grid();
        let Ok(first_set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(1), grid, 16, 8) else {
            panic!("first grid set should be created");
        };
        let Ok(second_set_id) = registry.create_grid_set("Water".to_string(), SpriteId(2), grid, 8, 8) else {
            panic!("second grid set should be created");
        };
        let Some(first_set) = registry.get_set(first_set_id) else {
            panic!("first set should be present");
        };
        let Some(second_set) = registry.get_set(second_set_id) else {
            panic!("second set should be present");
        };

        assert_ne!(first_set_id, second_set_id);
        assert_eq!(first_set.tile_ids.len(), 2);
        assert_eq!(second_set.tile_ids.len(), 1);
        assert_ne!(first_set.tile_ids[0], second_set.tile_ids[0]);
        assert_eq!(first_set.sprite_id, SpriteId(1));
        assert_eq!(second_set.sprite_id, SpriteId(2));
    }

    #[test]
    fn tile_registry_round_trip_when_sets_exist_then_preserves_regions_and_next_ids() {
        let mut registry = TileRegistry::default();
        let grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 2,
            margin_y: 3,
            spacing_x: 1,
            spacing_y: 2,
        };
        let Ok(set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(7), grid, 21, 24) else {
            panic!("grid set should be created");
        };
        let Some(set) = registry.get_set(set_id) else {
            panic!("created set should be present");
        };
        let Some(last_tile_id) = set.tile_ids.last().copied() else {
            panic!("grid set should contain tile entries");
        };
        let Ok(ron) = ron::to_string(&registry) else {
            panic!("tile registry should serialize");
        };
        let Ok(mut loaded) = ron::from_str::<TileRegistry>(&ron) else {
            panic!("tile registry should deserialize");
        };
        let Some(loaded_set) = loaded.get_set(set_id) else {
            panic!("set should survive round-trip");
        };

        assert_eq!(loaded_set.region_for(last_tile_id), Some(TileRegion { x: 11, y: 13, width: 8, height: 8 }));
        assert_eq!(loaded.set_for_definition(last_tile_id).map(|set| set.id), Some(set_id));
        let next_grid = single_cell_grid();
        let Ok(next_set_id) = loaded.create_grid_set("Water".to_string(), SpriteId(8), next_grid, 8, 8) else {
            panic!("next set should be created");
        };
        let Some(next_set) = loaded.get_set(next_set_id) else {
            panic!("next set should be present");
        };

        assert_eq!(next_set_id.0, set_id.0 + 1);
        assert!(next_set.tile_ids[0].0 > last_tile_id.0);
    }

    #[test]
    fn tile_source_when_set_created_without_source_then_metadata_is_none() {
        let mut registry = TileRegistry::default();
        let Ok(set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(7), single_cell_grid(), 8, 8) else {
            panic!("grid set should be created");
        };

        let Some(set) = registry.get_set(set_id) else {
            panic!("created set should be present");
        };

        assert!(set.source.is_none());
    }

    #[test]
    fn tile_source_when_attached_to_set_then_path_grid_and_cell_identity_round_trip() {
        let mut registry = TileRegistry::default();
        let grid = single_cell_grid();
        let Ok(set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(7), grid, 16, 16) else {
            panic!("grid set should be created");
        };
        let Some(set) = registry.get_set(set_id) else {
            panic!("created set should be present");
        };
        let source = match two_column_grid_source(grid, &set.tile_ids) {
            Ok(source) => source,
            Err(error) => panic!("test source path should be valid: {error}"),
        };
        let Ok(previous) = registry.replace_set_source(set_id, Some(source.clone())) else {
            panic!("tile set should exist when attaching source metadata");
        };
        assert!(previous.is_none());

        let Ok(ron) = ron::to_string(&registry) else {
            panic!("registry should serialize");
        };
        let Ok(mut loaded) = ron::from_str::<TileRegistry>(&ron) else {
            panic!("registry should deserialize");
        };
        let Some(loaded_set) = loaded.get_set(set_id) else {
            panic!("set should survive round-trip");
        };

        assert_eq!(loaded_set.source.as_ref(), Some(&source));
        let Ok(previous) = loaded.replace_set_source(set_id, None) else {
            panic!("tile set should exist when clearing source metadata");
        };
        assert_eq!(previous, Some(source));
    }

    #[test]
    fn grid_set_when_created_then_entries_resolve_to_row_major_regions() {
        let mut registry = TileRegistry::default();
        let grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 2,
            margin_y: 3,
            spacing_x: 1,
            spacing_y: 2,
        };

        let Ok(set_id) = registry.create_grid_set("Ground".to_string(), SpriteId(7), grid, 21, 24) else {
            panic!("valid grid set should be created");
        };
        let Some(set) = registry.get_set(set_id) else {
            panic!("created set should be present");
        };

        assert_eq!(set.tile_ids.len(), 4);
        assert_eq!(set.region_for(set.tile_ids[0]), Some(TileRegion { x: 2, y: 3, width: 8, height: 8 }));
        assert_eq!(set.region_for(set.tile_ids[3]), Some(TileRegion { x: 11, y: 13, width: 8, height: 8 }));
    }
}
