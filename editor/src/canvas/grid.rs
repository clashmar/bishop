use crate::{
    app::control::camera_controller::EditorCameraController,
    canvas::grid_shader::{GridParams, GridRenderer},
    world::world_editor::LINE_THICKNESS_MULTIPLIER,
};
use bishop::prelude::*;
use glam::vec2;

/// Draw a grid overlay for the editor using a shader.
pub fn draw_grid(
    ctx: &mut WgpuContext,
    grid_renderer: &GridRenderer,
    camera: &Camera2D,
    grid_size: f32,
) {
    let scalar = EditorCameraController::scalar_zoom(ctx, camera);
    if !grid_is_renderable(scalar) {
        return;
    }

    let params = GridParams {
        camera_pos: camera.target,
        camera_zoom: scalar,
        viewport_size: vec2(ctx.screen_width(), ctx.screen_height()),
        grid_size,
        line_color: Color::GREY.with_alpha(0.25),
        line_thickness: LINE_THICKNESS_MULTIPLIER / 2.0,
    };

    grid_renderer.draw(ctx, &params);
}

fn grid_is_renderable(scalar_zoom: f32) -> bool {
    scalar_zoom.is_finite() && scalar_zoom > 0.0
}

#[cfg(test)]
mod tests {
    use super::grid_is_renderable;
    use crate::app::control::camera_controller::MIN_ZOOM;

    #[test]
    fn grid_is_renderable_at_minimum_camera_zoom() {
        assert!(grid_is_renderable(MIN_ZOOM));
        assert!(grid_is_renderable(MIN_ZOOM * 2.0));
    }

    #[test]
    fn grid_is_not_renderable_for_invalid_camera_zoom() {
        assert!(!grid_is_renderable(0.0));
        assert!(!grid_is_renderable(-MIN_ZOOM));
        assert!(!grid_is_renderable(f32::NAN));
        assert!(!grid_is_renderable(f32::INFINITY));
    }
}
