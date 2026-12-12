use super::TilemapPaneState;
use bishop::prelude::{vec2, Color, Draw, DrawTextureParams, Rect, WgpuContext};
use engine_core::assets::SpriteManager;
use engine_core::tiles::{TileDefId, TileRegistry, TileSet};
use widgets::constants::colors;
use widgets::Button;

const PALETTE_COLUMNS: usize = 12;
const PALETTE_MIN_ROWS: usize = 10;
const TILE_IMAGE_INSET: f32 = 2.0;

pub(super) struct PaletteGridCell {
    pub(super) tile_id: TileDefId,
    pub(super) source: Rect,
    pub(super) grid_rect: Rect,
    pub(super) image_rect: Rect,
}

pub(super) struct PaletteGridLayout {
    pub(super) cells: Vec<PaletteGridCell>,
    pub(super) columns: usize,
    pub(super) rows: usize,
    pub(super) bounds: Rect,
}

pub(super) fn draw_palette_grid(
    ctx: &mut WgpuContext,
    rect: Rect,
    set: &TileSet,
    state: &mut TilemapPaneState,
    tile_registry: &TileRegistry,
    sprite_manager: &mut SpriteManager,
) -> f32 {
    let texture = sprite_manager.get_texture_from_id(ctx, set.sprite_id);
    let layout = layout_palette_grid(set, rect);
    ctx.draw_rectangle(
        layout.bounds.x,
        layout.bounds.y,
        layout.bounds.w,
        layout.bounds.h,
        Color::new(0.34, 0.34, 0.34, 1.0),
    );
    for row in 0..layout.rows {
        for column in 0..layout.columns {
            let grid_rect = Rect::new(
                layout.bounds.x + column as f32 * layout.bounds.w / layout.columns as f32,
                layout.bounds.y + row as f32 * layout.bounds.h / layout.rows as f32,
                layout.bounds.w / layout.columns as f32,
                layout.bounds.h / layout.rows as f32,
            );
            ctx.draw_rectangle_lines(
                grid_rect.x,
                grid_rect.y,
                grid_rect.w,
                grid_rect.h,
                1.0,
                Color::new(0.52, 0.52, 0.52, 1.0),
            );
        }
    }
    for cell in layout.cells {
        let clicked = Button::new(cell.grid_rect, "").plain().show(ctx);
        ctx.draw_texture_ex(
            texture,
            cell.image_rect.x,
            cell.image_rect.y,
            Color::WHITE,
            DrawTextureParams {
                source: Some(cell.source),
                dest_size: Some(vec2(cell.image_rect.w, cell.image_rect.h)),
                ..Default::default()
            },
        );
        if state.selected_tile_id == Some(cell.tile_id)
            || state.brush_tile_id == Some(cell.tile_id)
        {
            ctx.draw_rectangle_lines(
                cell.grid_rect.x,
                cell.grid_rect.y,
                cell.grid_rect.w,
                cell.grid_rect.h,
                2.0,
                colors::DEFAULT_ACCENT_COLOR,
            );
        }
        if clicked {
            state.select_entry(tile_registry, cell.tile_id);
        }
    }
    layout.bounds.h
}

pub(super) fn layout_palette_grid(set: &TileSet, bounds: Rect) -> PaletteGridLayout {
    let entries = set
        .tile_ids
        .iter()
        .filter_map(|tile_id| set.region_for(*tile_id).map(|region| (*tile_id, region)))
        .collect::<Vec<_>>();
    let rows = PALETTE_MIN_ROWS.max(entries.len().div_ceil(PALETTE_COLUMNS));
    let cell_size = bounds.w / PALETTE_COLUMNS as f32;
    let canvas_height = cell_size * rows as f32;
    let cells = entries
        .into_iter()
        .enumerate()
        .map(|(index, (tile_id, region))| {
            let column = index % PALETTE_COLUMNS;
            let row = index / PALETTE_COLUMNS;
            let grid_rect = Rect::new(
                bounds.x + column as f32 * cell_size,
                bounds.y + row as f32 * cell_size,
                cell_size,
                cell_size,
            );
            let source = region.to_source_rect();
            let image_size = (cell_size - TILE_IMAGE_INSET * 2.0).max(0.0);
            let scale = (image_size / source.w.max(1.0))
                .min(image_size / source.h.max(1.0));
            let image_width = source.w * scale;
            let image_height = source.h * scale;
            let image_rect = Rect::new(
                grid_rect.x + (cell_size - image_width) / 2.0,
                grid_rect.y + (cell_size - image_height) / 2.0,
                image_width,
                image_height,
            );
            PaletteGridCell {
                tile_id,
                source,
                grid_rect,
                image_rect,
            }
        })
        .collect();

    PaletteGridLayout {
        cells,
        columns: PALETTE_COLUMNS,
        rows,
        bounds: Rect::new(bounds.x, bounds.y, bounds.w, canvas_height),
    }
}

#[cfg(test)]
mod tests {
    use super::layout_palette_grid;
    use bishop::prelude::Rect;
    use engine_core::ecs::SpriteId;
    use engine_core::tiles::{TileDefId, TileGrid, TileRegistry};

    fn test_grid() -> TileGrid {
        TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 2,
            margin_y: 3,
            spacing_x: 2,
            spacing_y: 1,
        }
    }

    #[test]
    fn tile_palette_grid_places_each_entry_in_a_discrete_palette_cell() {
        let mut registry = TileRegistry::default();
        let set_id = registry
            .create_grid_set("Grid".to_string(), SpriteId(1), test_grid(), 24, 23)
            .expect("valid grid should create a tile set");
        let set = registry.get_set(set_id).expect("tile set should exist");

        let layout = layout_palette_grid(set, Rect::new(10.0, 20.0, 240.0, 0.0));

        assert_eq!(layout.columns, 12);
        assert_eq!(layout.rows, 10);
        assert_eq!(layout.bounds, Rect::new(10.0, 20.0, 240.0, 200.0));
        assert_eq!(layout.cells.len(), 4);
        assert_eq!(layout.cells[0].tile_id, TileDefId(1));
        assert_eq!(layout.cells[0].grid_rect, Rect::new(10.0, 20.0, 20.0, 20.0));
        assert_eq!(layout.cells[0].image_rect, Rect::new(12.0, 22.0, 16.0, 16.0));
        assert_eq!(layout.cells[1].tile_id, TileDefId(2));
        assert_eq!(layout.cells[1].grid_rect, Rect::new(30.0, 20.0, 20.0, 20.0));
        assert_eq!(layout.cells[2].tile_id, TileDefId(3));
        assert_eq!(layout.cells[2].grid_rect, Rect::new(50.0, 20.0, 20.0, 20.0));
        assert_eq!(layout.cells[3].tile_id, TileDefId(4));
        assert_eq!(layout.cells[3].grid_rect, Rect::new(70.0, 20.0, 20.0, 20.0));
        assert_eq!(layout.cells[1].source, Rect::new(12.0, 3.0, 8.0, 8.0));
    }

    #[test]
    fn tile_palette_grid_adds_rows_when_a_set_has_more_than_one_hundred_twenty_entries() {
        let mut registry = TileRegistry::default();
        let grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 0,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };
        let set_id = registry
            .create_grid_set("Grid".to_string(), SpriteId(1), grid, 96, 88)
            .expect("valid grid should create a tile set");
        let set = registry.get_set(set_id).expect("tile set should exist");

        let layout = layout_palette_grid(set, Rect::new(0.0, 0.0, 240.0, 0.0));

        assert_eq!(layout.columns, 12);
        assert_eq!(layout.rows, 11);
        assert_eq!(layout.cells.len(), 132);
        assert_eq!(layout.cells[120].grid_rect, Rect::new(0.0, 200.0, 20.0, 20.0));
    }

    #[test]
    fn tile_palette_grid_packs_entries_into_cells_when_source_entries_are_removed() {
        let mut registry = TileRegistry::default();
        let set_id = registry
            .create_grid_set("Grid".to_string(), SpriteId(1), test_grid(), 24, 23)
            .expect("valid grid should create a tile set");
        let removed_id = registry
            .get_set(set_id)
            .expect("tile set should exist")
            .tile_ids[1];
        registry.remove(removed_id);
        let set = registry.get_set(set_id).expect("tile set should remain");

        let layout = layout_palette_grid(set, Rect::new(10.0, 20.0, 240.0, 0.0));

        assert_eq!(layout.cells.len(), 3);
        assert_eq!(layout.cells[1].tile_id, TileDefId(3));
        assert_eq!(layout.cells[1].grid_rect, Rect::new(30.0, 20.0, 20.0, 20.0));
    }
}
