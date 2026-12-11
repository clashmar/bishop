use bishop::{Draw, Input, Text, prelude::{Color, Rect, Vec2, WgpuContext}};
use crate::gui::field_layout::{LABEL_WIDTH, draw_label};
use widgets::{
    InputCommit, MouseButton, NumberInput, Widget, WidgetId, color_picker_blocks_canvas,
    number_input_reset,
    consume_click, is_click_consumed, is_context_menu_open, is_dropdown_open,
    constants::{colors, layout},
};

pub(crate) const DIRECTION_CONTROL_HEIGHT: f32 = 64.0;
const DIRECTION_ANGLE_TURN: u16 = 360;
const DIRECTION_ANGLE_MAX: u16 = DIRECTION_ANGLE_TURN - 1;
const DIAL_SIZE: f32 = 56.0;
const DIAL_RADIUS: f32 = 24.0;

/// Compass and numeric control for a normalized direction.
#[derive(Default)]
pub(crate) struct DirectionControl {
    dragging: bool,
    drag_start: Option<Vec2>,
    angle_editing: bool,
    angle_start: Option<u16>,
}

/// Result of one compass or numeric direction edit.
pub(crate) struct DirectionControlEdit {
    pub(crate) direction: Vec2,
    pub(crate) editing: bool,
    pub(crate) committed: bool,
    pub(crate) cancelled: bool,
}

impl DirectionControl {
    pub(crate) fn reset(&mut self, angle_id: WidgetId) {
        self.dragging = false;
        self.drag_start = None;
        if self.angle_editing {
            number_input_reset(angle_id);
        }
        self.angle_editing = false;
        self.angle_start = None;
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        current: Vec2,
        angle_id: WidgetId,
    ) -> DirectionControlEdit {
        let dial_rect = Rect::new(rect.x + LABEL_WIDTH, y, DIAL_SIZE, DIAL_SIZE);
        let center = Vec2::new(dial_rect.x + DIAL_SIZE * 0.5, dial_rect.y + DIAL_SIZE * 0.5);
        let mut direction = direction_from_delta(current).unwrap_or(Vec2::X);
        let mut compass_committed = false;
        let mut compass_cancelled = false;
        let mut compass_active = false;
        let interactive = !blocked
            && !is_dropdown_open()
            && !is_context_menu_open()
            && !color_picker_blocks_canvas();

        if !interactive {
            compass_cancelled = self.dragging;
            self.dragging = false;
        } else if !self.dragging
            && ctx.is_mouse_button_pressed(MouseButton::Left)
            && ctx.is_mouse_over(dial_rect)
            && !is_click_consumed()
        {
            self.dragging = true;
            self.drag_start = Some(direction);
            compass_active = true;
            consume_click();
        }

        if self.dragging {
            compass_active = true;
            if ctx.is_mouse_button_down(MouseButton::Left)
                || ctx.is_mouse_button_pressed(MouseButton::Left)
                || ctx.is_mouse_button_released(MouseButton::Left)
            {
                let mouse = ctx.mouse_position();
                if let Some(next_direction) =
                    direction_from_delta(Vec2::new(mouse.0 - center.x, mouse.1 - center.y))
                {
                    direction = next_direction;
                }
                consume_click();
            }
            if ctx.is_mouse_button_released(MouseButton::Left) {
                compass_committed = true;
                self.dragging = false;
                self.drag_start = None;
            }
        }
        if compass_cancelled {
            direction = self.drag_start.take().unwrap_or(direction);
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

        let interrupted_angle = blocked && self.angle_editing;
        let interrupted_angle_start = if interrupted_angle {
            self.angle_editing = false;
            let start = self.angle_start.take();
            number_input_reset(angle_id);
            start
        } else {
            None
        };
        if let Some(start) = interrupted_angle_start {
            direction = direction_from_angle(start);
        }
        let angle_label_x = dial_rect.x + DIAL_SIZE + 8.0;
        ctx.draw_text(
            "Drag to aim",
            angle_label_x,
            y + 10.0,
            layout::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );
        ctx.draw_text(
            "Angle:",
            angle_label_x,
            y + 41.0,
            layout::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );
        let current_angle = direction_to_angle(direction);
        let angle_rect = Rect::new(angle_label_x + 52.0, y + 29.0, 64.0, 26.0);
        let (angle, angle_commit) = NumberInput::new(angle_id, angle_rect, current_angle)
            .min(0u16)
            .max(DIRECTION_ANGLE_MAX)
            .blocked(blocked)
            .show(ctx);
        let angle = angle.clamp(0, DIRECTION_ANGLE_MAX);
        let was_angle_editing = self.angle_editing;
        let angle_cancelled = interrupted_angle
            || (was_angle_editing && angle_commit == InputCommit::Unchanged);
        let angle_committed = angle_commit == InputCommit::Committed;
        let angle_active = angle_commit == InputCommit::Previewing;
        if angle_active && !was_angle_editing {
            self.angle_start = Some(current_angle);
        }
        self.angle_editing = angle_active;
        if angle_cancelled {
            direction = direction_from_angle(self.angle_start.take().unwrap_or(current_angle));
        } else if angle_active || angle_committed {
            direction = direction_from_angle(angle);
        }
        if angle_committed {
            self.angle_start = None;
        }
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

        DirectionControlEdit {
            direction,
            editing: compass_active || angle_active,
            committed: compass_committed || angle_committed,
            cancelled: compass_cancelled || angle_cancelled,
        }
    }
}

/// Converts a whole-degree angle to a positive-Y-down unit vector.
pub(crate) fn direction_from_angle(degrees: u16) -> Vec2 {
    let radians = f32::from(degrees).to_radians();
    Vec2::new(radians.cos(), radians.sin())
}

/// Converts a positive-Y-down direction to its nearest whole-degree angle.
pub(crate) fn direction_to_angle(direction: Vec2) -> u16 {
    direction
        .y
        .atan2(direction.x)
        .to_degrees()
        .rem_euclid(f32::from(DIRECTION_ANGLE_TURN))
        .round() as u16
        % DIRECTION_ANGLE_TURN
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
    use super::{
        DIRECTION_ANGLE_MAX, direction_from_angle, direction_from_delta, direction_to_angle,
    };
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
    fn direction_angle_round_trip_uses_positive_y_down_degrees() {
        assert_eq!(DIRECTION_ANGLE_MAX, 359);
        for (degrees, direction) in [
            (0, Vec2::X),
            (90, Vec2::Y),
            (180, Vec2::NEG_X),
            (270, Vec2::NEG_Y),
            (359, direction_from_angle(359)),
        ] {
            let converted = direction_from_angle(degrees);
            assert!((converted - direction).length_squared() < 1.0e-6);
            assert_eq!(direction_to_angle(converted), degrees);
        }
    }

    #[test]
    fn direction_from_delta_when_at_dial_center_then_rejects_zero_vector() {
        assert_eq!(direction_from_delta(Vec2::ZERO), None);
    }
}
