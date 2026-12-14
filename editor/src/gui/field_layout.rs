use bishop::{Text, prelude::{Rect, Vec2, WgpuContext}};
use widgets::{
    InputCommit, NumberInput, Slider, SliderState, Widget, WidgetId,
    constants::{colors, layout},
};

pub(crate) const INSPECTOR_CONTENT_INSET: f32 = layout::INSPECTOR_CONTENT_INSET;
pub(crate) const COLLAPSIBLE_CONTENT_INSET: f32 = layout::INSPECTOR_COLLAPSIBLE_CONTENT_INSET;
pub(crate) const FIELD_HEIGHT: f32 = layout::INSPECTOR_FIELD_ROW_HEIGHT;
pub(crate) const FIELD_GAP: f32 = layout::INSPECTOR_FIELD_ROW_GAP;
pub(crate) const LABEL_CONTROL_GAP: f32 = layout::INSPECTOR_LABEL_CONTROL_GAP;
pub(crate) const LABEL_WIDTH: f32 = 100.0;
pub(crate) const LABEL_Y_OFFSET: f32 = layout::INSPECTOR_LABEL_BASELINE_OFFSET;
pub(crate) const NUMERIC_INPUT_WIDTH: f32 = 72.0;
pub(crate) const NUMERIC_SLIDER_GAP: f32 = 8.0;
pub(crate) const TOP_PADDING: f32 = layout::WIDGET_SPACING;
pub(crate) const BOTTOM_GUTTER: f32 = 10.0;

pub(crate) fn draw_label(ctx: &mut WgpuContext, label: &str, rect: Rect, y: f32) {
    ctx.draw_text(
        label,
        rect.x,
        y + LABEL_Y_OFFSET,
        layout::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
}

pub(crate) fn field_rect(rect: Rect, y: f32) -> Rect {
    field_rect_with_label_width(rect, y, LABEL_WIDTH)
}

pub(crate) fn field_rect_with_label_width(rect: Rect, y: f32, label_width: f32) -> Rect {
    let field_x = rect.x + label_width + LABEL_CONTROL_GAP;
    let field_width = (rect.w - label_width - LABEL_CONTROL_GAP).max(0.0);
    Rect::new(field_x, y, field_width, FIELD_HEIGHT)
}

pub(crate) fn numeric_slider_rects(rect: Rect, y: f32) -> (Rect, Rect) {
    numeric_slider_rects_with_label_width(rect, y, LABEL_WIDTH)
}

pub(crate) fn numeric_slider_rects_with_label_width(
    rect: Rect,
    y: f32,
    label_width: f32,
) -> (Rect, Rect) {
    let field = field_rect_with_label_width(rect, y, label_width);
    let input_width = NUMERIC_INPUT_WIDTH.min((field.w - NUMERIC_SLIDER_GAP).max(0.0));
    let input = Rect::new(field.x, y, input_width, FIELD_HEIGHT);
    let slider_x = input.x + input.w + NUMERIC_SLIDER_GAP;
    let slider = Rect::new(
        slider_x,
        y,
        (field.x + field.w - slider_x).max(0.0),
        FIELD_HEIGHT,
    );
    (input, slider)
}

pub(crate) fn draw_float_slider(
    ctx: &mut WgpuContext,
    blocked: bool,
    rect: Rect,
    y: f32,
    input_id: WidgetId,
    slider_id: WidgetId,
    current: f32,
    max: f32,
    decimal_places: u32,
) -> (f32, bool) {
    draw_float_slider_with_label_width(
        ctx,
        blocked,
        rect,
        y,
        input_id,
        slider_id,
        current,
        max,
        decimal_places,
        LABEL_WIDTH,
    )
}

pub(crate) fn draw_float_slider_with_label_width(
    ctx: &mut WgpuContext,
    blocked: bool,
    rect: Rect,
    y: f32,
    input_id: WidgetId,
    slider_id: WidgetId,
    current: f32,
    max: f32,
    decimal_places: u32,
    label_width: f32,
) -> (f32, bool) {
    draw_float_slider_with_range_and_label_width(
        ctx,
        blocked,
        rect,
        y,
        input_id,
        slider_id,
        current,
        0.0,
        max,
        decimal_places,
        label_width,
    )
}

pub(crate) fn draw_float_slider_with_range_and_label_width(
    ctx: &mut WgpuContext,
    blocked: bool,
    rect: Rect,
    y: f32,
    input_id: WidgetId,
    slider_id: WidgetId,
    current: f32,
    min: f32,
    max: f32,
    decimal_places: u32,
    label_width: f32,
) -> (f32, bool) {
    let current = normalized_slider_value(current, min, max, decimal_places);
    let (input_rect, slider_rect) =
        numeric_slider_rects_with_label_width(rect, y, label_width);
    let (typed, input_commit) = NumberInput::new(input_id, input_rect, current)
        .min(min)
        .max(max)
        .blocked(blocked)
        .show(ctx);
    let (slider_value, slider_state) = Slider::new(slider_id, slider_rect, min, max, current)
        .blocked(blocked)
        .show(ctx);
    let input_changed = input_active(input_commit);
    let slider_changed = !matches!(slider_state, SliderState::Unchanged);
    let value = if slider_changed {
        slider_value
    } else if input_changed {
        typed
    } else {
        current
    };
    (
        normalized_slider_value(value, min, max, decimal_places),
        input_changed || slider_changed,
    )
}

pub(crate) fn draw_integer_slider(
    ctx: &mut WgpuContext,
    blocked: bool,
    rect: Rect,
    y: f32,
    input_id: WidgetId,
    slider_id: WidgetId,
    current: i32,
    min: i32,
    max: i32,
) -> (i32, bool) {
    let current = current.clamp(min, max);
    let (input_rect, slider_rect) = numeric_slider_rects(rect, y);
    let (typed, input_commit) = NumberInput::new(input_id, input_rect, current)
        .min(min)
        .max(max)
        .blocked(blocked)
        .show(ctx);
    let (slider_value, slider_state) = Slider::new(
        slider_id,
        slider_rect,
        min as f32,
        max as f32,
        current as f32,
    )
    .blocked(blocked)
    .show(ctx);
    let input_changed = input_active(input_commit);
    let slider_changed = !matches!(slider_state, SliderState::Unchanged);
    let value = if slider_changed {
        slider_value.round() as i32
    } else if input_changed {
        typed
    } else {
        current
    };
    (value.clamp(min, max), input_changed || slider_changed)
}

pub(crate) fn draw_vector2_input(
    ctx: &mut WgpuContext,
    blocked: bool,
    rect: Rect,
    y: f32,
    input_ids: (WidgetId, WidgetId),
    current: Vec2,
) -> (Vec2, bool) {
    let field = field_rect(rect, y);
    let gap = NUMERIC_SLIDER_GAP;
    let input_width = ((field.w - gap).max(0.0)) / 2.0;
    let x_rect = Rect::new(field.x, y, input_width, FIELD_HEIGHT);
    let y_rect = Rect::new(field.x + input_width + gap, y, input_width, FIELD_HEIGHT);
    let current_x = if current.x.is_finite() { current.x } else { 0.0 };
    let current_y = if current.y.is_finite() { current.y } else { 0.0 };
    let (x, x_commit) = NumberInput::new(input_ids.0, x_rect, current_x)
        .blocked(blocked)
        .show(ctx);
    let (y_value, y_commit) = NumberInput::new(input_ids.1, y_rect, current_y)
        .blocked(blocked)
        .show(ctx);
    let x_active = input_active(x_commit) && x.is_finite();
    let y_active = input_active(y_commit) && y_value.is_finite();
    (
        Vec2::new(
            if x_active { x } else { current_x },
            if y_active { y_value } else { current_y },
        ),
        x_active || y_active,
    )
}

pub(crate) fn input_active(commit: InputCommit) -> bool {
    matches!(commit, InputCommit::Previewing | InputCommit::Committed)
}

pub(crate) fn round_to_dp(value: f32, decimal_places: u32) -> f32 {
    let factor = 10_f32.powi(decimal_places as i32);
    let rounded = (value * factor).round() / factor;
    if (rounded - rounded.round()).abs() < 1e-6 {
        rounded.round()
    } else {
        rounded
    }
}

pub(crate) fn normalized_slider_value(
    value: f32,
    min: f32,
    max: f32,
    decimal_places: u32,
) -> f32 {
    let value = if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    };
    round_to_dp(value, decimal_places)
}

#[cfg(test)]
mod tests {
    use super::{
        LABEL_CONTROL_GAP, NUMERIC_INPUT_WIDTH, NUMERIC_SLIDER_GAP, LABEL_WIDTH,
        numeric_slider_rects, numeric_slider_rects_with_label_width, normalized_slider_value,
    };
    use bishop::prelude::Rect;

    #[test]
    fn numeric_slider_rects_keep_a_compact_input_and_use_remaining_width() {
        let (input, slider) = numeric_slider_rects(Rect::new(10.0, 20.0, 300.0, 30.0), 45.0);

        let field_x = 10.0 + LABEL_WIDTH + LABEL_CONTROL_GAP;
        assert_eq!(input, Rect::new(field_x, 45.0, NUMERIC_INPUT_WIDTH, 30.0));
        assert_eq!(
            slider,
            Rect::new(
                field_x + NUMERIC_INPUT_WIDTH + NUMERIC_SLIDER_GAP,
                45.0,
                300.0 - LABEL_WIDTH - LABEL_CONTROL_GAP - NUMERIC_INPUT_WIDTH - NUMERIC_SLIDER_GAP,
                30.0,
            ),
        );
    }

    #[test]
    fn numeric_slider_rects_reserve_space_for_a_long_label() {
        let (input, slider) = numeric_slider_rects_with_label_width(
            Rect::new(10.0, 20.0, 300.0, 30.0),
            45.0,
            140.0,
        );

        let field_x = 10.0 + 140.0 + LABEL_CONTROL_GAP;
        assert_eq!(input, Rect::new(field_x, 45.0, NUMERIC_INPUT_WIDTH, 30.0));
        assert_eq!(
            slider,
            Rect::new(
                field_x + NUMERIC_INPUT_WIDTH + NUMERIC_SLIDER_GAP,
                45.0,
                300.0 - 140.0 - LABEL_CONTROL_GAP - NUMERIC_INPUT_WIDTH - NUMERIC_SLIDER_GAP,
                30.0,
            ),
        );
    }

    #[test]
    fn normalized_slider_value_clamps_and_rounds_to_the_requested_precision() {
        assert_eq!(normalized_slider_value(1.236, 0.0, 4.0, 2), 1.24);
        assert_eq!(normalized_slider_value(5.0, 0.0, 4.0, 2), 4.0);
    }
}
