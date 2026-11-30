use bishop::prelude::{vec2, Color, Draw, DrawTextureParams, Rect, Text, WgpuContext};
use engine_core::game::GameCtxMut;
use engine_core::tiles::{TileDefId, TileSet};
use widgets::constants::{colors, layout};

const TOP_LABEL_HEIGHT: f32 = 22.0;
const PREVIEW_SIZE: f32 = 40.0;
const ROW_GAP: f32 = layout::WIDGET_SPACING;

/// Height reserved for the selected entry's set source information.
pub(super) const TILE_SET_SOURCE_INFO_HEIGHT: f32 =
    TOP_LABEL_HEIGHT + PREVIEW_SIZE + ROW_GAP * 2.0;

/// Draws the selected entry's set metadata and atlas region preview.
pub(super) fn draw_tile_set_source_preview(
    ctx: &mut WgpuContext,
    rect: Rect,
    tile_id: TileDefId,
    set: &TileSet,
    game_ctx: &mut GameCtxMut,
) -> bool {
    let Some(source) = set.region_for(tile_id).map(|region| region.to_source_rect()) else {
        return false;
    };

    ctx.draw_text(
        &format!("{} · Tile {}", set.name, tile_id.0),
        rect.x,
        rect.y + 18.0,
        layout::DEFAULT_FONT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );

    let sprite_row_y = rect.y + TOP_LABEL_HEIGHT + ROW_GAP;
    let texture = game_ctx
        .sprite_manager
        .get_texture_from_id(ctx, set.sprite_id);
    ctx.draw_text(
        &format!("Sprite {} · {:.0}×{:.0}", set.sprite_id.0, texture.width(), texture.height()),
        rect.x,
        sprite_row_y + 14.0,
        layout::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
    ctx.draw_text(
        &format!(
            "Cell {}×{} · M {}×{} · S {}×{}",
            set.grid.tile_width,
            set.grid.tile_height,
            set.grid.margin_x,
            set.grid.margin_y,
            set.grid.spacing_x,
            set.grid.spacing_y
        ),
        rect.x,
        sprite_row_y + 30.0,
        layout::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );

    let preview_rect = Rect::new(
        rect.x + rect.w - PREVIEW_SIZE,
        sprite_row_y,
        PREVIEW_SIZE,
        PREVIEW_SIZE,
    );
    ctx.draw_texture_ex(
        texture,
        preview_rect.x,
        preview_rect.y,
        Color::WHITE,
        DrawTextureParams {
            source: Some(source),
            dest_size: Some(vec2(preview_rect.w, preview_rect.h)),
            ..Default::default()
        },
    );
    ctx.draw_rectangle_lines(
        preview_rect.x,
        preview_rect.y,
        preview_rect.w,
        preview_rect.h,
        2.0,
        Color::WHITE,
    );
    true
}
