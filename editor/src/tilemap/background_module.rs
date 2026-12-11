use bishop::{Color, Rect, WgpuContext};
use widgets::{ColorInput, Widget, WidgetId};

const BACKGROUND_COLOR_INPUT_ID: WidgetId = WidgetId(0x4247_434f);
const COLOR_INPUT_INSET: f32 = 10.0;
const COLOR_INPUT_TOP_PADDING: f32 = 6.0;
const COLOR_INPUT_HEIGHT: f32 = 30.0;

/// Edits the current room background color.
pub struct BackgroundModule {
    color_id: WidgetId,
    blocked: bool,
}

impl BackgroundModule {
    pub fn new() -> Self {
        Self {
            color_id: BACKGROUND_COLOR_INPUT_ID,
            blocked: false,
        }
    }

    pub(crate) fn set_blocked(&mut self, blocked: bool) {
        self.blocked = blocked;
    }

    pub(crate) fn draw(&mut self, ctx: &mut WgpuContext, rect: Rect, background: &mut Color) {
        let color_rect = Rect::new(
            rect.x + COLOR_INPUT_INSET,
            rect.y + COLOR_INPUT_TOP_PADDING,
            (rect.w - COLOR_INPUT_INSET * 2.0).max(0.0),
            COLOR_INPUT_HEIGHT,
        );
        let response = ColorInput::new(self.color_id, color_rect, *background)
            .blocked(self.blocked)
            .show(ctx);
        *background = response.color;
    }
}
