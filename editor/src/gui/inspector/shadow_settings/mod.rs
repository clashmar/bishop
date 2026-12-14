use bishop::prelude::{Rect, WgpuContext};
use engine_core::ecs::components::ShadowSettings;
use crate::gui::field_layout::{
    FIELD_GAP, FIELD_HEIGHT, LABEL_WIDTH, LABEL_Y_OFFSET, draw_float_slider,
    draw_float_slider_with_range_and_label_width, draw_label,
};
use widgets::{Label, WidgetId, constants::{colors, layout}};

const SHADOW_SOFTNESS_MAX: f32 = 32.0;
const SHADOW_SECTION_TITLE: &str = "Shadow";
const SHADOW_SOFTNESS_LABEL: &str = "Softness";
const SHADOW_STRENGTH_LABEL: &str = "Strength";
const SHADOW_FADE_LABEL: &str = "Fade";
const SHADOW_SOFTNESS_TOOLTIP: &str =
    "Controls how far the shadow's soft edge spreads, measured in world units.";
const SHADOW_STRENGTH_TOOLTIP: &str =
    "Controls shadow strength: 0 disables shadows and 1 applies full shadowing.";
const SHADOW_FADE_TOOLTIP: &str =
    "Controls linear shadow fading: 0 disables distance attenuation; 1 fully fades across the available shadow reach.";

#[derive(Default)]
pub(crate) struct ShadowSettingsSection {
    softness_id: WidgetId,
    softness_slider_id: WidgetId,
    strength_id: WidgetId,
    strength_slider_id: WidgetId,
    fade_strength_id: WidgetId,
    fade_strength_slider_id: WidgetId,
}

impl ShadowSettingsSection {
    pub(crate) fn rows(&self) -> usize {
        4
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        settings: &mut ShadowSettings,
    ) -> bool {
        draw_label(ctx, SHADOW_SECTION_TITLE, rect, y);
        let y = y + FIELD_HEIGHT + FIELD_GAP;
        draw_shadow_label(
            ctx,
            rect,
            y,
            SHADOW_SOFTNESS_LABEL,
            SHADOW_SOFTNESS_TOOLTIP,
        );
        let (softness, softness_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.softness_id,
            self.softness_slider_id,
            settings.softness,
            SHADOW_SOFTNESS_MAX,
            1,
        );
        if softness_active {
            settings.softness = softness;
        }

        let y = y + FIELD_HEIGHT + FIELD_GAP;
        draw_shadow_label(
            ctx,
            rect,
            y,
            SHADOW_STRENGTH_LABEL,
            SHADOW_STRENGTH_TOOLTIP,
        );
        let (strength, strength_active) = draw_float_slider_with_range_and_label_width(
            ctx,
            blocked,
            rect,
            y,
            self.strength_id,
            self.strength_slider_id,
            settings.strength,
            ShadowSettings::STRENGTH_MIN,
            ShadowSettings::STRENGTH_MAX,
            2,
            LABEL_WIDTH,
        );
        if strength_active {
            settings.strength = strength;
        }

        let y = y + FIELD_HEIGHT + FIELD_GAP;
        draw_shadow_label(ctx, rect, y, SHADOW_FADE_LABEL, SHADOW_FADE_TOOLTIP);
        let (fade_strength, fade_strength_active) =
            draw_float_slider_with_range_and_label_width(
                ctx,
                blocked,
                rect,
                y,
                self.fade_strength_id,
                self.fade_strength_slider_id,
                settings.fade_strength,
                ShadowSettings::FADE_STRENGTH_MIN,
                ShadowSettings::FADE_STRENGTH_MAX,
                2,
                LABEL_WIDTH,
            );
        if fade_strength_active {
            settings.fade_strength = fade_strength;
        }
        softness_active || strength_active || fade_strength_active
    }
}

fn draw_shadow_label(
    ctx: &mut WgpuContext,
    rect: Rect,
    y: f32,
    label: &str,
    tooltip: &str,
) {
    Label::at(label, rect.x, y + LABEL_Y_OFFSET)
        .font_size(layout::FIELD_TEXT_SIZE_16)
        .text_color(colors::DEFAULT_TEXT_COLOR)
        .tooltip(tooltip)
        .show(ctx);
}

#[cfg(test)]
mod tests;
