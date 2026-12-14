use std::cell::Cell;

use bishop::prelude::{Rect, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, TOP_PADDING, draw_float_slider,
    draw_label, draw_vector2_input,
};
use crate::gui::inspector::light_settings::LightSettingsControls;
use crate::gui::inspector::shadow_settings::ShadowSettingsSection;
use engine_core::ecs::{
    components::SpotLight,
    inspector::{
        factory::ModuleFactoryEntry,
        layout::InspectorBodyLayout,
        module::{CollapsibleComponentModule, InspectorModule},
    },
    Ecs, Entity,
};
use engine_core::game::GameCtxMut;
use widgets::WidgetId;

pub const SPOT_LIGHT_MODULE_TITLE: &str = "Spot Light";

const RANGE_MAX: f32 = 512.0;
const ATTENUATION_MAX: f32 = 10.0;
const ANGLE_MAX: f32 = 180.0;

#[derive(Default)]
pub struct SpotLightModule {
    settings_controls: LightSettingsControls,
    offset_ids: (WidgetId, WidgetId),
    direction_ids: (WidgetId, WidgetId),
    range_id: WidgetId,
    range_slider_id: WidgetId,
    attenuation_id: WidgetId,
    attenuation_slider_id: WidgetId,
    inner_angle_id: WidgetId,
    inner_angle_slider_id: WidgetId,
    outer_angle_id: WidgetId,
    outer_angle_slider_id: WidgetId,
    shadow_section: ShadowSettingsSection,
    was_editing: Cell<bool>,
}

impl InspectorModule for SpotLightModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(SpotLight::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        let Some(light) = ecs.get::<SpotLight>(entity) else {
            return false;
        };
        self.settings_controls.sync(&light.settings);
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        Ecs::remove_component::<SpotLight>(game_ctx, entity);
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
        let Some(light) = game_ctx.ecs.get_mut::<SpotLight>(entity) else {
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

        draw_label(ctx, "Direction:", rect, y);
        let (direction, direction_active) = draw_vector2_input(
            ctx,
            blocked,
            rect,
            y,
            self.direction_ids,
            light.direction,
        );
        if direction_active {
            light.direction = direction;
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

        draw_label(ctx, "Inner Angle:", rect, y);
        let outer_limit = finite_angle(light.outer_angle_degrees, 40.0).max(0.1);
        let (inner, inner_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.inner_angle_id,
            self.inner_angle_slider_id,
            light.inner_angle_degrees,
            outer_limit,
            1,
        );
        if inner_active {
            light.inner_angle_degrees = inner.min(outer_limit);
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Outer Angle:", rect, y);
        let inner_limit = finite_angle(light.inner_angle_degrees, 20.0);
        let (outer, outer_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.outer_angle_id,
            self.outer_angle_slider_id,
            light.outer_angle_degrees,
            ANGLE_MAX,
            1,
        );
        if outer_active {
            light.outer_angle_degrees = outer.max(inner_limit);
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

fn finite_angle(value: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, ANGLE_MAX)
    } else {
        default
    }
}

inventory::submit! {
    ModuleFactoryEntry {
        type_name: SpotLight::TYPE_NAME,
        title: SPOT_LIGHT_MODULE_TITLE,
        tooltip: "Configures spotlight direction, cone, range, common lighting, and shadows.",
        factory: || Box::new(
            CollapsibleComponentModule::new(SpotLightModule::default())
                .with_title(SPOT_LIGHT_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}

#[cfg(test)]
mod tests;
