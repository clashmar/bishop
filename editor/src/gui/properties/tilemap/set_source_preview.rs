use bishop::prelude::{Rect, Text, WgpuContext};
use engine_core::tiles::{TileDefId, TileSet};
use widgets::constants::{colors, layout};

pub(super) const TILE_SET_SOURCE_INFO_HEIGHT: f32 = 24.0;

pub(super) fn draw_tile_set_source_preview(
    ctx: &mut WgpuContext,
    rect: Rect,
    tile_id: TileDefId,
    set: &TileSet,
) -> bool {
    if set.region_for(tile_id).is_none() {
        return false;
    }

    ctx.draw_text(
        &format!("{} · Tile {}", set.name, tile_id.0),
        rect.x,
        rect.y + 18.0,
        layout::DEFAULT_FONT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
    true
}
