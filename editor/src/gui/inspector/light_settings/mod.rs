use std::cell::Cell;

use bishop::prelude::{Color, Rect, Vec3, WgpuContext};
use engine_core::ecs::components::{
    LightSettings, LightStyle, LightingLayerScope, ShadowSettings,
};
use crate::gui::field_layout::{
    FIELD_GAP, FIELD_HEIGHT, LABEL_WIDTH, draw_float_slider, draw_float_slider_with_label_width,
    draw_integer_slider, draw_label, field_rect, field_rect_with_label_width, input_active,
};
use widgets::{ColorInput, ColorInputEdit, Dropdown, Widget, WidgetId};

const INTENSITY_MAX: f32 = 20.0;
const SHADOW_SOFTNESS_MAX: f32 = 32.0;
const SHADOW_SOFTNESS_LABEL_WIDTH: f32 = LABEL_WIDTH + 44.0;
const PIXEL_SIZE_MIN: i32 = 1;
const PIXEL_SIZE_MAX: i32 = 16;

/// Shared controls used by source-specific light and glow inspectors.
#[derive(Default)]
pub(crate) struct LightSettingsControls {
    color_id: WidgetId,
    intensity_id: WidgetId,
    intensity_slider_id: WidgetId,
    scope_id: WidgetId,
    style_id: WidgetId,
    pixel_size_id: WidgetId,
    pixel_size_slider_id: WidgetId,
    pixel_size_visible: Cell<bool>,
    was_editing: Cell<bool>,
}

#[derive(Default)]
pub(crate) struct ShadowSettingsControls {
    softness_id: WidgetId,
    softness_slider_id: WidgetId,
}

impl ShadowSettingsControls {
    pub(crate) fn rows(&self) -> usize {
        1
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        settings: &mut ShadowSettings,
    ) -> bool {
        draw_label(ctx, "Shadow Softness:", rect, y);
        let (softness, active) = draw_float_slider_with_label_width(
            ctx,
            blocked,
            rect,
            y,
            self.softness_id,
            self.softness_slider_id,
            settings.softness,
            SHADOW_SOFTNESS_MAX,
            1,
            SHADOW_SOFTNESS_LABEL_WIDTH,
        );
        if active {
            settings.softness = softness;
        }
        active
    }
}

impl LightSettingsControls {
    pub(crate) fn sync(&self, settings: &LightSettings) {
        self.pixel_size_visible
            .set(settings.style == LightStyle::Pixel);
    }

    pub(crate) fn rows(&self) -> usize {
        4 + usize::from(self.pixel_size_visible.get())
    }

    /// Returns the row count without the fixed layer-scope row.
    pub(crate) fn rows_without_scope(&self) -> usize {
        3 + usize::from(self.pixel_size_visible.get())
    }

    pub(crate) fn was_input_active(&self) -> bool {
        self.was_editing.get()
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        settings: &mut LightSettings,
    ) -> f32 {
        self.draw_with_scope(ctx, blocked, rect, y, settings, true)
    }

    /// Draws shared settings while fixing the light scope to all visible layers.
    pub(crate) fn draw_without_scope(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        settings: &mut LightSettings,
    ) -> f32 {
        self.draw_with_scope(ctx, blocked, rect, y, settings, false)
    }

    fn draw_with_scope(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        y: f32,
        settings: &mut LightSettings,
        scope_editable: bool,
    ) -> f32 {
        self.was_editing.set(false);
        let mut y = y;

        draw_label(ctx, "Color:", rect, y);
        let current_color = Color::new(settings.color.x, settings.color.y, settings.color.z, 1.0);
        let (color_response, color_commit) =
            ColorInput::new(self.color_id, field_rect(rect, y), current_color)
                .opacity_enabled(false)
                .blocked(blocked)
                .show_with_commit(ctx);
        match color_response.edit {
            ColorInputEdit::Preview { .. } | ColorInputEdit::Commit { .. } => {
                let color = color_response.color;
                settings.color = Vec3::new(color.r, color.g, color.b);
                self.was_editing.set(true);
            }
            ColorInputEdit::Cancel { initial } => {
                settings.color = Vec3::new(initial.r, initial.g, initial.b);
                self.was_editing.set(true);
            }
            ColorInputEdit::None if input_active(color_commit) => {
                let color = color_response.color;
                settings.color = Vec3::new(color.r, color.g, color.b);
                self.was_editing.set(true);
            }
            ColorInputEdit::None => {}
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Intensity:", rect, y);
        let (intensity, intensity_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.intensity_id,
            self.intensity_slider_id,
            settings.intensity,
            INTENSITY_MAX,
            2,
        );
        if intensity_active {
            settings.intensity = intensity;
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        if scope_editable {
            draw_label(ctx, "Layer Scope:", rect, y);
            let scope_label = settings.layer_scope.to_string();
            if let Some(scope) = Dropdown::new(
                self.scope_id,
                field_rect_with_label_width(rect, y, LABEL_WIDTH + 8.0),
                &scope_label,
                &LightingLayerScope::ALL,
                |scope| scope.to_string(),
            )
            .suppressed(blocked)
            .show(ctx)
            {
                settings.layer_scope = scope;
                self.was_editing.set(true);
            }
            y += FIELD_HEIGHT + FIELD_GAP;
        } else {
            settings.layer_scope = LightingLayerScope::AllVisibleLayers;
        }
        draw_label(ctx, "Style:", rect, y);
        let style_label = settings.style.to_string();
        if let Some(style) = Dropdown::new(
            self.style_id,
            field_rect(rect, y),
            &style_label,
            &LightStyle::ALL,
            |style| style.to_string(),
        )
        .suppressed(blocked)
        .show(ctx)
        {
            settings.style = style;
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        if settings.style == LightStyle::Pixel {
            draw_label(ctx, "Pixel Size:", rect, y);
            let (pixel_size, pixel_size_active) = draw_integer_slider(
                ctx,
                blocked,
                rect,
                y,
                self.pixel_size_id,
                self.pixel_size_slider_id,
                settings.pixel_size,
                PIXEL_SIZE_MIN,
                PIXEL_SIZE_MAX,
            );
            if pixel_size_active {
                settings.pixel_size = pixel_size;
                self.was_editing.set(true);
            }
            y += FIELD_HEIGHT + FIELD_GAP;
        }

        settings.normalize();
        self.sync(settings);
        y
    }
}

#[cfg(test)]
mod tests;
