use super::brush_preview::resolve_brush_source;
use bishop::prelude::Rect;
use engine_core::ecs::SpriteId;
use engine_core::tiles::{TileDefId, TileGrid, TileRegistry};

#[test]
fn tile_brush_when_switching_sets_then_resolves_the_active_entries_source() {
    let mut registry = TileRegistry::default();
    let first_grid = TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 0,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    };
    assert!(registry.create_grid_set("First".to_string(), SpriteId(2), first_grid, 8, 8).is_ok());
    let active_grid = TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 2,
        margin_y: 3,
        spacing_x: 1,
        spacing_y: 2,
    };
    let Ok(set_id) = registry.create_grid_set("Active".to_string(), SpriteId(7), active_grid, 21, 24) else {
        panic!("valid grid set should be created");
    };
    let tile_id = registry.get_set(set_id).expect("set should exist").tile_ids[1];

    assert_eq!(
        resolve_brush_source(&registry, tile_id),
        Some((SpriteId(7), Rect::new(11.0, 3.0, 8.0, 8.0)))
    );
}

#[test]
fn tile_brush_when_entry_is_not_owned_by_a_set_then_has_no_source() {
    let registry = TileRegistry::default();

    assert_eq!(resolve_brush_source(&registry, TileDefId(1)), None);
}
