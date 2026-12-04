use crate::ecs::SpriteId;
use crate::tiles::{TileDef, TileDefId, TileGrid, TileGridError, TileSet, TileSetId, TileSetSource};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
    use crate::tiles::tile_definition_component_snapshot;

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
