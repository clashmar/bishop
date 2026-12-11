use crate::ecs::SpriteId;
use crate::storage::resource_manifest::ResourceKey;
use crate::tiles::{
    TileDef, TileDefId, TileGrid, TileGridError, TileSet, TileSetId, TileSetRefreshEntry,
    TileSetSource,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// Stores authored tile definitions by id.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TileRegistry {
    #[serde(
        serialize_with = "crate::storage::ordered_map::serialize",
        deserialize_with = "crate::storage::ordered_map::deserialize"
    )]
    definitions: HashMap<TileDefId, TileDef>,
    #[serde(
        serialize_with = "crate::storage::ordered_map::serialize",
        deserialize_with = "crate::storage::ordered_map::deserialize"
    )]
    sets: HashMap<TileSetId, TileSet>,
    #[serde(
        serialize_with = "crate::storage::ordered_map::serialize",
        deserialize_with = "crate::storage::ordered_map::deserialize"
    )]
    tile_set_by_definition: HashMap<TileDefId, TileSetId>,
    next_tile_def_id: usize,
    next_tile_set_id: usize,
}

impl TileRegistry {
    /// Creates a tile set from a grid that fits within the source image.
    pub fn create_grid_set(
        &mut self,
        name: String,
        sprite_id: SpriteId,
        grid: TileGrid,
        source_width: u32,
        source_height: u32,
    ) -> Result<TileSetId, TileGridError> {
        let regions = grid.regions_for_source(source_width, source_height)?;
        let id = TileSetId(self.next_tile_set_id.max(1));
        let tile_ids: Vec<_> = regions
            .iter()
            .map(|_| {
                self.insert(TileDef {
                    sprite_id,
                    components: Vec::new(),
                })
            })
            .collect();
        self.next_tile_set_id = id.0 + 1;
        for tile_id in &tile_ids {
            self.tile_set_by_definition.insert(*tile_id, id);
        }
        self.sets.insert(id, TileSet::new(id, name, sprite_id, grid, tile_ids, regions));
        Ok(id)
    }

    /// Returns the tile set for `id`.
    pub fn get_set(&self, id: TileSetId) -> Option<&TileSet> {
        self.sets.get(&id)
    }

    /// Replaces a set's source metadata and returns its previous value.
    /// Returns the set ID when no set with that ID exists.
    pub fn replace_set_source(
        &mut self,
        id: TileSetId,
        source: Option<TileSetSource>,
    ) -> Result<Option<TileSetSource>, TileSetId> {
        let set = self.sets.get_mut(&id).ok_or(id)?;
        Ok(std::mem::replace(&mut set.source, source))
    }

    /// Replaces a tile set's grid entries while retaining selected definition IDs.
    ///
    /// New entries with no existing ID receive fresh definitions. Existing definitions
    /// that are not present in `entries` are removed. The previous set and definitions
    /// are returned for undo or rollback.
    pub fn replace_set_grid(
        &mut self,
        id: TileSetId,
        grid: TileGrid,
        source_path: ResourceKey,
        entries: Vec<TileSetRefreshEntry>,
    ) -> Result<(TileSet, Vec<(TileDefId, TileDef)>), TileSetId> {
        let set = self.sets.get(&id).ok_or(id)?;
        let mut used_ids = BTreeSet::new();
        let mut used_cells = BTreeSet::new();
        for entry in &entries {
            if !used_cells.insert(entry.cell) {
                return Err(id);
            }
            if let Some(tile_id) = entry.existing_tile_id {
                if !used_ids.insert(tile_id)
                    || self.tile_set_by_definition.get(&tile_id) != Some(&id)
                    || !self.definitions.contains_key(&tile_id)
                {
                    return Err(id);
                }
            }
        }

        let previous_set = set.clone();
        let mut previous_definitions = Vec::with_capacity(previous_set.tile_ids.len());
        for tile_id in &previous_set.tile_ids {
            let definition = self.definitions.get(tile_id).ok_or(id)?;
            previous_definitions.push((*tile_id, definition.clone()));
        }
        let sprite_id = previous_set.sprite_id;
        let mut new_tile_ids = Vec::with_capacity(entries.len());
        for entry in &entries {
            let tile_id = match entry.existing_tile_id {
                Some(tile_id) => tile_id,
                None => self.insert(TileDef {
                    sprite_id,
                    components: Vec::new(),
                }),
            };
            new_tile_ids.push(tile_id);
        }

        let retained_ids = new_tile_ids.iter().copied().collect::<BTreeSet<_>>();
        self.tile_set_by_definition.retain(|_, set_id| *set_id != id);
        for tile_id in &previous_set.tile_ids {
            if !retained_ids.contains(tile_id) {
                self.definitions.remove(tile_id);
            }
        }
        let entry_cells = new_tile_ids
            .iter()
            .copied()
            .zip(entries.iter().map(|entry| entry.cell))
            .collect();
        let source = TileSetSource { source_path, grid, entry_cells };
        let set = self.sets.get_mut(&id).ok_or(id)?;
        set.replace_grid(
            grid,
            new_tile_ids.clone(),
            entries.iter().map(|entry| entry.region).collect(),
            source,
        );
        for tile_id in new_tile_ids {
            self.tile_set_by_definition.insert(tile_id, id);
        }
        Ok((previous_set, previous_definitions))
    }

    /// Returns the set that owns `tile_id`.
    pub fn set_for_definition(&self, tile_id: TileDefId) -> Option<&TileSet> {
        let set_id = self.tile_set_by_definition.get(&tile_id)?;
        self.sets.get(set_id)
    }

    /// Renames a tile set and returns its previous name.
    pub fn rename_set(&mut self, id: TileSetId, name: String) -> Option<String> {
        let set = self.sets.get_mut(&id)?;
        Some(std::mem::replace(&mut set.name, name))
    }

    /// Removes a tile set and all definitions owned by it.
    pub fn remove_set(&mut self, id: TileSetId) -> Option<(TileSet, Vec<(TileDefId, TileDef)>)> {
        let set = self.sets.remove(&id)?;
        let mut definitions = Vec::with_capacity(set.tile_ids.len());
        for tile_id in &set.tile_ids {
            self.tile_set_by_definition.remove(tile_id);
            if let Some(definition) = self.definitions.remove(tile_id) {
                definitions.push((*tile_id, definition));
            }
        }
        Some((set, definitions))
    }

    /// Restores a tile set with its existing definition IDs and metadata.
    pub fn restore_set(&mut self, set: TileSet, definitions: Vec<(TileDefId, TileDef)>) {
        self.next_tile_set_id = self.next_tile_set_id.max(set.id.0 + 1);
        for (tile_id, definition) in definitions {
            self.next_tile_def_id = self.next_tile_def_id.max(tile_id.0 + 1);
            self.definitions.insert(tile_id, definition);
            self.tile_set_by_definition.insert(tile_id, set.id);
        }
        self.sets.insert(set.id, set);
    }

    /// Returns an iterator over stored tile sets.
    pub fn iter_sets(&self) -> impl Iterator<Item = (TileSetId, &TileSet)> {
        self.sets.iter().map(|(&id, set)| (id, set))
    }

    /// Inserts a tile definition and returns its id.
    pub fn insert(&mut self, def: TileDef) -> TileDefId {
        let id = TileDefId(self.next_tile_def_id.max(1));
        self.next_tile_def_id = id.0 + 1;
        self.definitions.insert(id, def);
        id
    }

    /// Returns the tile definition for `id`.
    pub fn get(&self, id: TileDefId) -> Option<&TileDef> {
        self.definitions.get(&id)
    }

    /// Replaces the definition stored at `id`.
    pub fn replace(&mut self, id: TileDefId, def: TileDef) {
        self.definitions.insert(id, def);
        self.next_tile_def_id = self.next_tile_def_id.max(id.0 + 1);
    }

    /// Returns an iterator over stored tile definitions.
    pub fn iter(&self) -> impl Iterator<Item = (TileDefId, &TileDef)> {
        self.definitions.iter().map(|(&id, def)| (id, def))
    }

    /// Removes the tile definition stored at `id`.
    pub fn remove(&mut self, id: TileDefId) -> Option<TileDef> {
        if let Some(set_id) = self.tile_set_by_definition.remove(&id)
            && let Some(set) = self.sets.get_mut(&set_id)
        {
            set.remove_tile(id);
        }
        self.definitions.remove(&id)
    }

    /// Returns the number of stored tile definitions.
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// Returns true when no tile definitions are stored.
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::{Solid, SpriteId};
    use crate::storage::resource_manifest::ResourceKey;
    use crate::tiles::{
        GridCell, TileRegion, TileSetRefreshEntry, tile_definition_component_snapshot,
    };
    use std::collections::BTreeMap;

    #[test]
    fn tile_registry_refresh_when_grid_changes_then_preserves_matches_and_returns_undo_snapshot() {
        let mut registry = TileRegistry::default();
        let old_grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 0,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };
        let set_id = registry
            .create_grid_set("terrain".to_string(), SpriteId(7), old_grid, 16, 8)
            .expect("old source should fit grid");
        let old_set = registry.get_set(set_id).expect("set should exist");
        let retained_id = old_set.tile_ids[0];
        let removed_id = old_set.tile_ids[1];
        let source_path = ResourceKey::from_wire("assets/tile_sources/terrain.aseprite")
            .expect("valid source key should parse");
        let old_source = TileSetSource {
            source_path: source_path.clone(),
            grid: old_grid,
            entry_cells: BTreeMap::from([
                (retained_id, GridCell { column: 0, row: 0 }),
                (removed_id, GridCell { column: 1, row: 0 }),
            ]),
        };
        registry
            .replace_set_source(set_id, Some(old_source))
            .expect("set source should be replaceable");
        let component = tile_definition_component_snapshot(Solid(true));
        registry.replace(
            retained_id,
            TileDef {
                sprite_id: SpriteId(7),
                components: vec![component.clone()],
            },
        );
        let new_grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 1,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };

        let undo = registry
            .replace_set_grid(
                set_id,
                new_grid,
                source_path,
                vec![
                    TileSetRefreshEntry {
                        existing_tile_id: Some(retained_id),
                        cell: GridCell { column: 0, row: 0 },
                        region: TileRegion { x: 1, y: 0, width: 8, height: 8 },
                    },
                    TileSetRefreshEntry {
                        existing_tile_id: None,
                        cell: GridCell { column: 1, row: 0 },
                        region: TileRegion { x: 9, y: 0, width: 8, height: 8 },
                    },
                ],
            )
            .expect("valid refresh should replace grid data");

        let refreshed = registry.get_set(set_id).expect("set should remain");
        assert_eq!(refreshed.grid, new_grid);
        assert_eq!(refreshed.tile_ids.len(), 2);
        assert_eq!(registry.get(retained_id).unwrap().components, vec![component.clone()]);
        assert!(registry.get(removed_id).is_none());
        assert!(refreshed.source.is_some());
        assert!(registry
            .set_for_definition(refreshed.tile_ids[1])
            .is_some());

        registry.remove_set(set_id).expect("refreshed set should remove");
        registry.restore_set(undo.0, undo.1);
        let restored = registry.get_set(set_id).expect("undo snapshot should restore");
        assert_eq!(restored.tile_ids, vec![retained_id, removed_id]);
        assert_eq!(restored.grid, old_grid);
        assert_eq!(registry.get(retained_id).unwrap().components, vec![component]);
    }

    #[test]
    fn tile_registry_round_trip_when_serialized_then_tile_definitions_persist() {
        let mut registry = TileRegistry::default();
        let tile_id = registry.insert(TileDef {
            sprite_id: SpriteId(7),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        });

        let ron = ron::to_string(&registry).expect("tile registry should serialize");
        let loaded: TileRegistry = ron::from_str(&ron).expect("tile registry should deserialize");

        let def = loaded.get(tile_id).expect("tile definition should survive round-trip");
        assert_eq!(def.sprite_id, SpriteId(7));
        assert_eq!(def.components, vec![tile_definition_component_snapshot(Solid(true))]);
    }
}
