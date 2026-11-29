use bishop::prelude::{Camera, Camera2D, Draw, Vec2, WgpuContext};
use engine_core::theme::with_theme;

pub(crate) fn draw_world_origin(ctx: &mut WgpuContext, camera: &Camera2D) {
    let origin = camera.world_to_screen(Vec2::ZERO, ctx.screen_width(), ctx.screen_height());
    ctx.set_default_camera();

    let color = with_theme(|theme| theme.primary);
    ctx.draw_line(
        origin.x - 10.0,
        origin.y,
        origin.x + 10.0,
        origin.y,
        2.0,
        color,
    );
    ctx.draw_line(
        origin.x,
        origin.y - 10.0,
        origin.x,
        origin.y + 10.0,
        2.0,
        color,
    );
    ctx.draw_circle(origin.x, origin.y, 2.0, color);
}
