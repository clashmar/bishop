use bishop::prelude::{BishopContext, Color, DrawTextureParams, Rect};
use engine_core::assets::SpriteManager;
use engine_core::ecs::SpriteId;
use engine_core::tiles::{TileDefId, TileRegistry, resolve_tile_atlas_source};

/// Returns the atlas source for a tile brush entry.
pub(super) fn resolve_brush_source(
    tile_registry: &TileRegistry,
    tile_id: TileDefId,
) -> Option<(SpriteId, Rect)> {
    resolve_tile_atlas_source(tile_registry, tile_id)
}

/// Draws a brush entry at its target cell.
pub(super) fn draw_brush_preview<C: BishopContext>(
    ctx: &mut C,
    sprite_manager: &mut SpriteManager,
    sprite_id: SpriteId,
    source: Rect,
    destination: Rect,
    opacity: f32,
) {
    let texture = sprite_manager.get_texture_from_id(ctx, sprite_id);
    ctx.draw_texture_ex(
        texture,
        destination.x,
        destination.y,
        Color::new(1.0, 1.0, 1.0, opacity),
        DrawTextureParams {
            source: Some(source),
            dest_size: Some(destination.size()),
            ..Default::default()
        },
    );
}
