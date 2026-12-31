use crate::ui::text::*;
use crate::ui::widgets::*;
use std::time::Instant;
use widgets::constants::layout;
use widgets::theme::with_theme;

const PADDING: f32 = 20.0;
const MAX_TOAST_WIDTH: f32 = 640.0;

/// A simple toast that disappears after a short delay.
pub struct Toast {
    /// Text that will be shown.
    pub msg: String,
    /// When the toast was created.
    start: Instant,
    /// How long the toast stays visible (seconds).
    pub duration: f32,
    /// Whether the toast is currently visible.
    pub active: bool,
    /// If true, the toast never auto-expires from the timer.
    persistent: bool,
    /// When set, cycles `.`/`..`/`...` after the base text.
    throb_base_msg: Option<String>,
}

impl Toast {
    /// Create a new toast that lives for `duration` seconds.
    pub fn new<S: Into<String>>(msg: S, duration: f32) -> Self {
        Self {
            msg: msg.into(),
            start: Instant::now(),
            duration,
            active: true,
            persistent: false,
            throb_base_msg: None,
        }
    }

    /// Create a persistent toast that throb-animates with cycling dots and never auto-expires.
    pub fn new_throbbing<S: Into<String>>(msg: S) -> Self {
        let msg_string = msg.into();
        Self {
            persistent: true,
            throb_base_msg: Some(msg_string.clone()),
            duration: f32::MAX,
            ..Self::new(msg_string, 0.0)
        }
    }

    /// Reset the internal timer. Useful with a non-zero `duration` as a safety-net expiry.
    pub fn refresh(&mut self) {
        self.start = Instant::now();
    }

    /// Call each frame. Draws the toast if it is still alive.
    pub fn update<C: BishopContext>(&mut self, ctx: &mut C) {
        if !self.active {
            return;
        }
        if !self.persistent && self.start.elapsed().as_secs_f32() >= self.duration {
            self.active = false;
            return;
        }

        let display_msg = self.throb_display_msg();
        let measure_msg = self.throb_measure_msg();
        let font_size = layout::DEFAULT_FONT_SIZE_16;
        let margin = PADDING.min(ctx.screen_width() / 2.0).min(ctx.screen_height() / 2.0);
        let max_bg_width = (ctx.screen_width() - margin * 2.0).clamp(0.0, MAX_TOAST_WIDTH);
        let max_bg_height = (ctx.screen_height() - margin * 2.0).max(0.0);
        let max_text_width = (max_bg_width - PADDING * 2.0).max(1.0);
        let mut lines = wrap_text(ctx, &display_msg, max_text_width, font_size);
        let measure_lines = wrap_text(ctx, &measure_msg, max_text_width, font_size);
        let line_dims = measure_text(ctx, "Ag", font_size);
        let line_height = line_dims.height.max(font_size);
        let max_lines = ((max_bg_height - PADDING).max(line_height) / line_height).floor() as usize;
        truncate_lines(ctx, &mut lines, max_lines.max(1), max_text_width, font_size);
        let text_width = lines
            .iter()
            .chain(measure_lines.iter())
            .map(|line| measure_text(ctx, line, font_size).width)
            .fold(0.0_f32, f32::max)
            .min(max_text_width);
        let text_height = line_height * lines.len() as f32;
        let bg_width = (text_width + PADDING * 2.0).min(max_bg_width);
        let bg_height = (text_height + PADDING).min(max_bg_height);
        let bg_rect = Rect::new(
            margin,
            ctx.screen_height() - margin - bg_height,
            bg_width,
            bg_height,
        );

        ctx.draw_rectangle(
            bg_rect.x,
            bg_rect.y,
            bg_rect.w,
            bg_rect.h,
            with_theme(|t| t.overlay.with_alpha(0.7)),
        );

        for (index, line) in lines.iter().enumerate() {
            let line_dims = measure_text(ctx, line, font_size);
            draw_text_ui(
                ctx,
                line,
                bg_rect.x + PADDING,
                bg_rect.y + (bg_rect.h - text_height) / 2.0
                    + index as f32 * line_height
                    + line_dims.offset_y,
                font_size,
                with_theme(|t| t.text),
            );
        }
    }

    /// Returns the text to draw, including the throb dot suffix if applicable.
    fn throb_display_msg(&self) -> String {
        if let Some(ref base) = self.throb_base_msg {
            let dot_count = (self.start.elapsed().as_secs_f32() * 2.0) as usize % 3 + 1;
            format!("{}{}", base, ".".repeat(dot_count))
        } else {
            self.msg.clone()
        }
    }

    /// Returns the widest possible text (for rect measurement) to avoid jitter.
    fn throb_measure_msg(&self) -> String {
        if let Some(ref base) = self.throb_base_msg {
            format!("{}...", base)
        } else {
            self.msg.clone()
        }
    }
}

fn wrap_text<C: BishopContext>(ctx: &C, text: &str, max_width: f32, font_size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current_line = String::new();

    for word in text.split_whitespace() {
        let candidate = if current_line.is_empty() {
            word.to_owned()
        } else {
            format!("{current_line} {word}")
        };
        if !current_line.is_empty() {
            if measure_text(ctx, &candidate, font_size).width > max_width {
                lines.push(std::mem::take(&mut current_line));
            } else {
                current_line.push(' ');
            }
        }
        for character in word.chars() {
            let candidate = format!("{current_line}{character}");
            if !current_line.is_empty()
                && measure_text(ctx, &candidate, font_size).width > max_width
            {
                lines.push(std::mem::take(&mut current_line));
            }
            current_line.push(character);
        }
    }

    if !current_line.is_empty() {
        lines.push(current_line);
    }
    if lines.is_empty() && !text.is_empty() {
        lines.push(text.to_owned());
    }
    lines
}

fn truncate_lines<C: BishopContext>(
    ctx: &C,
    lines: &mut Vec<String>,
    max_lines: usize,
    max_width: f32,
    font_size: f32,
) {
    if lines.len() <= max_lines {
        return;
    }
    lines.truncate(max_lines);
    if let Some(last_line) = lines.last_mut() {
        *last_line = truncate_line(ctx, last_line, max_width, font_size);
    }
}

fn truncate_line<C: BishopContext>(ctx: &C, line: &str, max_width: f32, font_size: f32) -> String {
    let mut truncated = line.to_owned();
    loop {
        let candidate = format!("{truncated}…");
        if measure_text(ctx, &candidate, font_size).width <= max_width || truncated.is_empty() {
            return candidate;
        }
        truncated.pop();
    }
}

#[cfg(all(test, feature = "test-utils"))]
mod tests {
    use super::*;
    use bishop::prelude::*;
    use widgets::test_utils::WidgetTestContext;

    #[test]
    fn toast_centers_text_using_baseline_offset() {
        let text_dims = TextDimensions {
            width: 80.0,
            height: 16.0,
            offset_y: 12.0,
        };
        let mut ctx = WidgetTestContext::new();
        ctx.screen_height = 200.0;
        ctx.text_dims = Some(text_dims);
        let mut toast = Toast::new("Saved", 5.0);

        toast.update(&mut ctx);

        let bg = ctx.rect_calls[0];
        let text_call = &ctx.draw_text_calls[0];
        let expected_baseline_y = bg.y + (bg.h - text_dims.height) / 2.0 + text_dims.offset_y;

        assert_eq!(text_call.text, "Saved");
        assert_eq!(text_call.font_size, layout::DEFAULT_FONT_SIZE_16);
        assert_eq!(text_call.color, Color::WHITE);
        assert!((text_call.x - (bg.x + PADDING)).abs() < f32::EPSILON);
        assert!((text_call.y - expected_baseline_y).abs() < f32::EPSILON);
    }

    #[test]
    fn long_toast_wraps_and_stays_inside_screen_bounds() {
        let mut ctx = WidgetTestContext::new();
        ctx.screen_width = 220.0;
        ctx.screen_height = 180.0;
        let mut toast = Toast::new(
            "Web player runtime build failed because many diagnostic details were returned",
            5.0,
        );

        toast.update(&mut ctx);

        let bg = ctx.rect_calls[0];
        assert!(bg.x >= 0.0);
        assert!(bg.y >= 0.0);
        assert!(bg.x + bg.w <= ctx.screen_width);
        assert!(bg.y + bg.h <= ctx.screen_height);
        assert!(ctx.draw_text_calls.len() > 1);
        let rendered_text = ctx
            .draw_text_calls
            .iter()
            .map(|call| call.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            rendered_text,
            "Web player runtime build failed because many diagnostic details were returned"
        );
    }

    #[test]
    fn tall_toast_truncates_lines_to_fit_screen() {
        let mut ctx = WidgetTestContext::new();
        ctx.screen_width = 220.0;
        ctx.screen_height = 70.0;
        let mut toast = Toast::new("A very long toast message that needs many lines", 5.0);

        toast.update(&mut ctx);

        let bg = ctx.rect_calls[0];
        assert!(bg.y >= 0.0);
        assert!(bg.y + bg.h <= ctx.screen_height);
        assert_eq!(ctx.draw_text_calls.len(), 1);
        assert!(ctx
            .draw_text_calls
            .last()
            .is_some_and(|call| call.text.ends_with('…')));
    }

    #[test]
    fn new_throbbing_sets_persistent_and_throb_base() {
        let toast = Toast::new_throbbing("Building playtest");
        assert!(toast.persistent);
        assert_eq!(toast.throb_base_msg.as_deref(), Some("Building playtest"));
        assert!(toast.active);
    }

    #[test]
    fn persistent_toast_does_not_expire() {
        let text_dims = TextDimensions {
            width: 80.0,
            height: 16.0,
            offset_y: 12.0,
        };
        let mut ctx = WidgetTestContext::new();
        ctx.screen_height = 200.0;
        ctx.text_dims = Some(text_dims);
        let mut toast = Toast::new_throbbing("Working");
        std::thread::sleep(std::time::Duration::from_millis(10));
        toast.update(&mut ctx);
        assert!(
            toast.active,
            "persistent toast should still be active after duration expires"
        );
    }

    #[test]
    fn throb_display_msg_cycles_dots() {
        let toast = Toast::new_throbbing("Build");
        let msg = toast.throb_display_msg();
        assert!(
            msg == "Build." || msg == "Build.." || msg == "Build...",
            "throb display should end with 1-3 dots, got: {msg}"
        );
    }

    #[test]
    fn throb_measure_msg_is_widest_variant() {
        let toast = Toast::new_throbbing("Build");
        assert_eq!(toast.throb_measure_msg(), "Build...");
    }

    #[test]
    fn throb_measure_msg_falls_back_to_msg_when_no_throb() {
        let toast = Toast::new("Saved", 5.0);
        assert_eq!(toast.throb_measure_msg(), "Saved");
    }

    #[test]
    fn refresh_resets_start_time() {
        let mut toast = Toast::new_throbbing("Working");
        std::thread::sleep(std::time::Duration::from_millis(10));
        toast.refresh();
        let text_dims = TextDimensions {
            width: 80.0,
            height: 16.0,
            offset_y: 12.0,
        };
        let mut ctx = WidgetTestContext::new();
        ctx.screen_height = 200.0;
        ctx.text_dims = Some(text_dims);
        toast.update(&mut ctx);
        assert!(toast.active, "refreshed toast should still be active");
    }
}
