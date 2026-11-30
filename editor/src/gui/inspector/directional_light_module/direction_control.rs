use bishop::{Draw, Input, Text, prelude::{Color, Rect, Vec2, WgpuContext}};
use crate::gui::field_layout::{LABEL_WIDTH, draw_label};
use widgets::{
    MouseButton, color_picker_blocks_canvas, consume_click, is_click_consumed,
    is_context_menu_open, is_dropdown_open,
    constants::{colors, layout},
};

pub(super) const DIRECTION_CONTROL_HEIGHT: f32 = 64.0;
const DIAL_SIZE: f32 = 56.0;
const DIAL_RADIUS: f32 = 24.0;

#[derive(Default)]
pub(super) struct DirectionControl {
    dragging: bool,
}

impl DirectionControl {
    pub(super) fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        current: Vec2,
    ) -> (Vec2, bool) {
        let dial_rect = Rect::new(rect.x + LABEL_WIDTH, y, DIAL_SIZE, DIAL_SIZE);
        let center = Vec2::new(dial_rect.x + DIAL_SIZE * 0.5, dial_rect.y + DIAL_SIZE * 0.5);
        let mut direction = direction_from_delta(current).unwrap_or(Vec2::X);
        let mut changed = false;
        let interactive = !blocked
            && !is_dropdown_open()
            && !is_context_menu_open()
            && !color_picker_blocks_canvas();

        if !interactive {
            self.dragging = false;
        } else if !self.dragging
            && ctx.is_mouse_button_pressed(MouseButton::Left)
            && ctx.is_mouse_over(dial_rect)
            && !is_click_consumed()
        {
            self.dragging = true;
            consume_click();
        }

        if self.dragging {
            if ctx.is_mouse_button_down(MouseButton::Left)
                || ctx.is_mouse_button_pressed(MouseButton::Left)
                || ctx.is_mouse_button_released(MouseButton::Left)
            {
                let mouse = ctx.mouse_position();
                if let Some(next_direction) =
                    direction_from_delta(Vec2::new(mouse.0 - center.x, mouse.1 - center.y))
                {
                    changed = (next_direction - direction).length_squared() > f32::EPSILON;
                    direction = next_direction;
                }
                consume_click();
            }
            if ctx.is_mouse_button_released(MouseButton::Left) {
                self.dragging = false;
            }
        }

        draw_label(ctx, "Direction:", rect, y);
        ctx.draw_rectangle(
            dial_rect.x,
            dial_rect.y,
            dial_rect.w,
            dial_rect.h,
            Color::new(0.08, 0.09, 0.12, 1.0),
        );
        ctx.draw_circle_lines(
            center.x,
            center.y,
            DIAL_RADIUS,
            1.5,
            colors::DEFAULT_BORDER_COLOR,
        );
        ctx.draw_line(
            center.x - DIAL_RADIUS,
            center.y,
            center.x + DIAL_RADIUS,
            center.y,
            1.0,
            Color::new(0.3, 0.32, 0.36, 1.0),
        );
        ctx.draw_line(
            center.x,
            center.y - DIAL_RADIUS,
            center.x,
            center.y + DIAL_RADIUS,
            1.0,
            Color::new(0.3, 0.32, 0.36, 1.0),
        );

        let tip = center + direction * (DIAL_RADIUS - 5.0);
        let arrow_color = colors::DEFAULT_HIGHLIGHT_COLOR;
        ctx.draw_line(center.x, center.y, tip.x, tip.y, 2.5, arrow_color);
        let normal = Vec2::new(-direction.y, direction.x);
        let arrow_base = tip - direction * 7.0;
        for side in [-1.0, 1.0] {
            let wing = arrow_base + normal * (side * 4.0);
            ctx.draw_line(tip.x, tip.y, wing.x, wing.y, 2.0, arrow_color);
        }
        ctx.draw_circle(center.x, center.y, 2.5, colors::DEFAULT_TEXT_COLOR);

        ctx.draw_text(
            "Drag to aim",
            dial_rect.x + DIAL_SIZE + 8.0,
            y + 21.0,
            layout::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );
        let angle = direction.y.atan2(direction.x).to_degrees().rem_euclid(360.0);
        ctx.draw_text(
            &format!("{angle:.0}°"),
            dial_rect.x + DIAL_SIZE + 8.0,
            y + 44.0,
            layout::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );

        (direction, changed)
    }
}

fn direction_from_delta(delta: Vec2) -> Option<Vec2> {
    let length_squared = delta.length_squared();
    if !delta.x.is_finite()
        || !delta.y.is_finite()
        || !length_squared.is_finite()
        || length_squared <= f32::EPSILON
    {
        None
    } else {
        Some(delta / length_squared.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::direction_from_delta;
    use bishop::prelude::Vec2;

    #[test]
    fn direction_from_delta_when_pointing_right_then_returns_unit_x() {
        assert_eq!(direction_from_delta(Vec2::new(3.0, 0.0)), Some(Vec2::X));
    }

    #[test]
    fn direction_from_delta_when_pointing_down_then_preserves_y_down_orientation() {
        assert_eq!(direction_from_delta(Vec2::new(0.0, 4.0)), Some(Vec2::Y));
    }

    #[test]
    fn direction_from_delta_when_pointing_up_then_returns_negative_y() {
        assert_eq!(direction_from_delta(Vec2::new(0.0, -2.0)), Some(Vec2::NEG_Y));
    }

    #[test]
    fn direction_from_delta_when_at_dial_center_then_rejects_zero_vector() {
        assert_eq!(direction_from_delta(Vec2::ZERO), None);
    }
}
