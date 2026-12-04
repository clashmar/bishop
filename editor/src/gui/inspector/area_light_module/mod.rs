use std::cell::Cell;

use bishop::prelude::{Rect, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, TOP_PADDING, draw_float_slider, draw_label,
    draw_vector2_input,
};
use crate::gui::inspector::light_settings::LightSettingsControls;
use crate::gui::inspector::shadow_settings::ShadowSettingsSection;
use engine_core::ecs::{
    components::AreaLight,
    inspector::{
        factory::ModuleFactoryEntry,
        layout::InspectorBodyLayout,
        module::{CollapsibleComponentModule, InspectorModule},
    },
    Ecs, Entity,
};
use engine_core::game::GameCtxMut;
use widgets::WidgetId;

pub const AREA_LIGHT_MODULE_TITLE: &str = "Area Light";

const DIMENSION_MAX: f32 = 256.0;
const RANGE_MAX: f32 = 512.0;
const ROTATION_MAX: f32 = 360.0;
const ATTENUATION_MAX: f32 = 10.0;

#[derive(Default)]
pub struct AreaLightModule {
    settings_controls: LightSettingsControls,
    offset_ids: (WidgetId, WidgetId),
    width_id: WidgetId,
    width_slider_id: WidgetId,
    height_id: WidgetId,
    height_slider_id: WidgetId,
    rotation_id: WidgetId,
    rotation_slider_id: WidgetId,
    range_id: WidgetId,
    range_slider_id: WidgetId,
    attenuation_id: WidgetId,
    attenuation_slider_id: WidgetId,
    shadow_section: ShadowSettingsSection,
    was_editing: Cell<bool>,
}

impl InspectorModule for AreaLightModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(AreaLight::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        let Some(light) = ecs.get::<AreaLight>(entity) else {
            return false;
        };
        self.settings_controls.sync(&light.settings);
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        Ecs::remove_component::<AreaLight>(game_ctx, entity);
    }

    fn was_input_active(&self) -> bool {
        self.was_editing.get() || self.settings_controls.was_input_active()
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(self.settings_controls.rows() + 6 + self.shadow_section.rows(), FIELD_GAP)
            .bottom_gutter(BOTTOM_GUTTER)
    }

    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        game_ctx: &mut GameCtxMut,
        entity: Entity,
    ) {
        self.was_editing.set(false);
        let Some(light) = game_ctx.ecs.get_mut::<AreaLight>(entity) else {
            return;
        };
        let mut y = self.settings_controls.draw(
            ctx,
            blocked,
            rect,
            rect.y + TOP_PADDING,
            &mut light.settings,
        );

        draw_label(ctx, "Offset:", rect, y);
        let (offset, offset_active) = draw_vector2_input(
            ctx,
            blocked,
            rect,
            y,
            self.offset_ids,
            light.offset,
        );
        if offset_active {
            light.offset = offset;
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Width:", rect, y);
        let (width, width_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.width_id,
            self.width_slider_id,
            light.width,
            DIMENSION_MAX,
            1,
        );
        if width_active {
            light.width = width.max(0.1);
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Height:", rect, y);
        let (height, height_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.height_id,
            self.height_slider_id,
            light.height,
            DIMENSION_MAX,
            1,
        );
        if height_active {
            light.height = height.max(0.1);
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Rotation:", rect, y);
        let (rotation, rotation_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.rotation_id,
            self.rotation_slider_id,
            light.rotation_degrees,
            ROTATION_MAX,
            1,
        );
        if rotation_active {
            light.rotation_degrees = rotation;
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Range:", rect, y);
        let (range, range_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.range_id,
            self.range_slider_id,
            light.range,
            RANGE_MAX,
            1,
        );
        if range_active {
            light.range = range.max(0.1);
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Attenuation:", rect, y);
        let (attenuation, attenuation_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.attenuation_id,
            self.attenuation_slider_id,
            light.attenuation,
            ATTENUATION_MAX,
            2,
        );
        if attenuation_active {
            light.attenuation = attenuation;
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        if self
            .shadow_section
            .draw(ctx, blocked, rect, y, &mut light.shadow)
        {
            self.was_editing.set(true);
        }
    }
}

inventory::submit! {
    ModuleFactoryEntry {
        type_name: AreaLight::TYPE_NAME,
        title: AREA_LIGHT_MODULE_TITLE,
        tooltip: "Configures area-light dimensions, range, common lighting, and shadows.",
        factory: || Box::new(
            CollapsibleComponentModule::new(AreaLightModule::default())
                .with_title(AREA_LIGHT_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}

#[cfg(test)]
mod tests;
