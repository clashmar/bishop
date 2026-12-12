use crate::assets::sprite_manager::SpriteManager;
use crate::ecs::{CurrentFrame, Ecs, Pivot, Sprite, SpriteId, TilePlacement};
use crate::rendering::{EntityDrawParams, Renderable, RoomCompositionContext};
use crate::tiles::{TileDefId, TileRegistry};
use crate::worlds::RoomLayer;
use bishop::prelude::*;
use serde::{Deserialize, Serialize};
use serde_with::{FromInto, serde_as};
use std::collections::HashSet;

#[serde_as]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TileMap {
    pub width: usize,
    pub height: usize,
    #[serde_as(as = "FromInto<[f32; 4]>")]
    pub background: Color,
}

impl TileMap {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            background: Color::LIGHTGREY,
        }
    }
}

/// Resolves a tile entry to its owning atlas sprite and source rectangle.
pub fn resolve_tile_atlas_source(
    registry: &TileRegistry,
    tile_id: TileDefId,
) -> Option<(SpriteId, Rect)> {
    registry.get(tile_id)?;
    let set = registry.set_for_definition(tile_id)?;
    let region = set.region_for(tile_id)?;
    Some((set.sprite_id, region.to_source_rect()))
}

pub fn draw_room_tile_placements<C: BishopContext>(
    ctx: &mut C,
    ecs: &Ecs,
    layer: RoomLayer,
    composition: &RoomCompositionContext,
    tile_registry: &TileRegistry,
    sprite_manager: &mut SpriteManager,
    excluded_cells: &HashSet<(usize, usize)>,
) {
    let room_id = composition.room_id;
    let room_position = composition.room_position;
    let grid_size = composition.grid_size;

    for &entity in ecs.tile_entities_in_room_layer(room_id, layer).values() {
        let Some(tile) = ecs.get::<TilePlacement>(entity) else {
            continue;
        };
        if !should_draw_tile_placement(tile, excluded_cells) {
            continue;
        }
        let Some((sprite_id, source)) = resolve_tile_atlas_source(tile_registry, tile.definition) else {
            continue;
        };

        let tile_pos = Vec2::new(tile.grid_x as f32 * grid_size, tile.grid_y as f32 * grid_size)
            + room_position;
        let tile_bounds = Rect::new(tile_pos.x, tile_pos.y, grid_size, grid_size);
        let color = if layer == RoomLayer::Front {
            let Some(color) = composition
                .front_layer_composition(ecs, entity, Some(tile_bounds))
                .tint()
            else {
                continue;
            };
            color
        } else {
            if !composition.back_layer_bounds_visible(tile_bounds) {
                continue;
            }
            Color::WHITE
        };
        let params = EntityDrawParams {
            pos: tile_pos,
            pivot: Pivot::TopLeft,
            grid_size,
            color,
        };

        if let Some(current_frame) = ecs.get::<CurrentFrame>(entity)
            && current_frame.draw(ctx, sprite_manager, &params)
        {
            continue;
        }

        if let Some(sprite) = ecs.get::<Sprite>(entity)
            && sprite.draw(ctx, sprite_manager, &params)
        {
            continue;
        }

        let tex = sprite_manager.get_texture_from_id(ctx, sprite_id);
        ctx.draw_texture_ex(
            tex,
            tile_pos.x,
            tile_pos.y,
            color,
            DrawTextureParams {
                source: Some(source),
                dest_size: Some(Vec2::new(grid_size, grid_size)),
                ..Default::default()
            },
        );
    }
}

fn should_draw_tile_placement(
    placement: &TilePlacement,
    excluded_cells: &HashSet<(usize, usize)>,
) -> bool {
    !excluded_cells.contains(&(placement.grid_x, placement.grid_y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::CurrentRoom;
    use crate::ecs::SpriteId;
    use crate::tiles::{TileDef, TileDefId, TileGrid, TileRegion};
    use crate::worlds::room::RoomVariant;
    use crate::worlds::RoomId;

    #[test]
    fn placed_tile_when_atlas_region_is_set_then_source_rect_matches_entry_region() {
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
            panic!("valid tile set should be created");
        };
        let Some(tile_id) = registry.get_set(set_id).and_then(|set| set.tile_ids.get(1)).copied() else {
            panic!("set should contain a second tile entry");
        };

        let Some((sprite_id, source)) = resolve_tile_atlas_source(&registry, tile_id) else {
            panic!("tile entry should resolve its atlas source");
        };

        assert_eq!(sprite_id, SpriteId(7));
        assert_eq!(source, Rect::new(11.0, 3.0, 8.0, 8.0));
    }

    #[test]
    fn placed_tile_when_definition_is_missing_then_atlas_source_is_not_resolved() {
        let registry = TileRegistry::default();

        assert!(resolve_tile_atlas_source(&registry, TileDefId(1)).is_none());
    }

    #[test]
    fn placed_tile_when_definition_has_no_set_then_atlas_source_is_not_resolved() {
        let mut registry = TileRegistry::default();
        let tile_id = registry.insert(TileDef {
            sprite_id: SpriteId(7),
            components: Vec::new(),
        });

        assert!(resolve_tile_atlas_source(&registry, tile_id).is_none());
    }

    #[test]
    fn tile_region_when_converted_to_source_rect_then_pixel_bounds_are_preserved() {
        let source = TileRegion {
            x: 9,
            y: 17,
            width: 8,
            height: 8,
        }
        .to_source_rect();

        assert_eq!(source.x, 9.0);
        assert_eq!(source.y, 17.0);
        assert_eq!(source.w, 8.0);
        assert_eq!(source.h, 8.0);
    }

    #[test]
    fn room_variant_background_is_read_from_room_variant_not_tilemap() {
        let variant = RoomVariant {
            background: Color::MAGENTA,
            tilemap: TileMap {
                background: Color::GREEN,
                ..TileMap::new(4, 4)
            },
            ..Default::default()
        };

        assert_eq!(variant.background, Color::MAGENTA);
        assert_eq!(variant.tilemap.background, Color::GREEN);
    }

    #[test]
    fn tile_placement_when_preview_excludes_its_cell_then_is_not_drawn() {
        let placement = TilePlacement::new(TileDefId(1), 2, 3);
        let excluded_cells = HashSet::from([(2, 3)]);

        assert!(!should_draw_tile_placement(&placement, &excluded_cells));
        assert!(should_draw_tile_placement(
            &TilePlacement::new(TileDefId(1), 3, 3),
            &excluded_cells
        ));
    }

    #[test]
    fn room_tile_draw_entities_when_room_contains_non_tile_entity_then_returns_only_tiles() {
        let mut ecs = Ecs::default();
        let room_id = RoomId(1);
        let tile_entity = ecs.create_entity().finish();
        let non_tile_entity = ecs.create_entity().finish();

        ecs.insert_component(tile_entity, TilePlacement::new(TileDefId(1), 2, 3));
        ecs.insert_component(tile_entity, CurrentRoom::front(room_id));
        ecs.insert_component(non_tile_entity, CurrentRoom::front(room_id));

        ecs.room_entities.insert(room_id, std::iter::once(non_tile_entity).collect());

        let draw_entities: Vec<_> = ecs
            .tile_entities_in_room_layer(room_id, RoomLayer::Front)
            .values()
            .copied()
            .collect();

        assert_eq!(draw_entities, vec![tile_entity]);
    }

    #[test]
    fn room_tile_draw_entities_when_layer_is_back_then_returns_only_back_tiles() {
        let mut ecs = Ecs::default();
        let room_id = RoomId(1);
        let front_tile = ecs.create_entity().finish();
        let back_tile = ecs.create_entity().finish();

        ecs.insert_component(front_tile, TilePlacement::new(TileDefId(1), 2, 3));
        ecs.insert_component(front_tile, CurrentRoom::front(room_id));
        ecs.insert_component(back_tile, TilePlacement::new(TileDefId(2), 4, 5));
        ecs.insert_component(back_tile, CurrentRoom::new(room_id, RoomLayer::Back));

        let draw_entities: Vec<_> = ecs
            .tile_entities_in_room_layer(room_id, RoomLayer::Back)
            .values()
            .copied()
            .collect();

        assert_eq!(draw_entities, vec![back_tile]);
    }
}
