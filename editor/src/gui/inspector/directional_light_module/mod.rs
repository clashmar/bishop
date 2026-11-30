use std::cell::Cell;

use bishop::prelude::{Rect, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, TOP_PADDING, draw_float_slider, draw_label,
};
use crate::gui::inspector::light_settings::{
    LightSettingsControls, ShadowSettingsControls,
};
use engine_core::ecs::{
    components::DirectionalLight,
    inspector::{
        factory::ModuleFactoryEntry,
        layout::InspectorBodyLayout,
        module::{CollapsibleComponentModule, InspectorModule},
    },
    Ecs, Entity,
};
use engine_core::game::GameCtxMut;
use widgets::WidgetId;

mod direction_control;
use direction_control::{DIRECTION_CONTROL_HEIGHT, DirectionControl};

pub const DIRECTIONAL_LIGHT_MODULE_TITLE: &str = "Directional Light";

const RANGE_MAX: f32 = 512.0;
const ATTENUATION_MAX: f32 = 10.0;
const ANGLE_MAX: f32 = 180.0;

#[derive(Default)]
pub struct DirectionalLightModule {
    settings_controls: LightSettingsControls,
    direction_control: DirectionControl,
    range_id: WidgetId,
    range_slider_id: WidgetId,
    attenuation_id: WidgetId,
    attenuation_slider_id: WidgetId,
    inner_angle_id: WidgetId,
    inner_angle_slider_id: WidgetId,
    outer_angle_id: WidgetId,
    outer_angle_slider_id: WidgetId,
    shadow_controls: ShadowSettingsControls,
    was_editing: Cell<bool>,
}

impl InspectorModule for DirectionalLightModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(DirectionalLight::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        let Some(light) = ecs.get::<DirectionalLight>(entity) else {
            return false;
        };
        self.settings_controls.sync(&light.settings);
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        Ecs::remove_component::<DirectionalLight>(game_ctx, entity);
    }

    fn was_input_active(&self) -> bool {
        self.was_editing.get() || self.settings_controls.was_input_active()
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(self.settings_controls.rows(), FIELD_GAP)
            .gap(FIELD_GAP)
            .block(DIRECTION_CONTROL_HEIGHT)
            .gap(FIELD_GAP)
            .rows(4, FIELD_GAP)
            .gap(FIELD_GAP)
            .rows(self.shadow_controls.rows(), FIELD_GAP)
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
        let Some(light) = game_ctx.ecs.get_mut::<DirectionalLight>(entity) else {
            return;
        };
        let mut y = self.settings_controls.draw(
            ctx,
            blocked,
            rect,
            rect.y + TOP_PADDING,
            &mut light.settings,
        );

        let (direction, direction_active) = self.direction_control.draw(
            ctx,
            blocked,
            rect,
            y,
            light.direction,
        );
        if direction_active {
            light.direction = direction;
            self.was_editing.set(true);
        }
        y += DIRECTION_CONTROL_HEIGHT + FIELD_GAP;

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

        let outer_limit = finite_angle(light.outer_angle_degrees, 40.0).max(0.1);
        draw_label(ctx, "Inner Angle:", rect, y);
        let (inner_angle, inner_active) = draw_float_slider(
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
            light.inner_angle_degrees = inner_angle.min(outer_limit);
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Outer Angle:", rect, y);
        let (outer_angle, outer_active) = draw_float_slider(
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
            light.outer_angle_degrees = outer_angle.max(0.1);
            light.inner_angle_degrees = light.inner_angle_degrees.min(light.outer_angle_degrees);
            self.was_editing.set(true);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        if self
            .shadow_controls
            .draw(ctx, blocked, rect, y, &mut light.shadow)
        {
            self.was_editing.set(true);
        }
    }
}

fn finite_angle(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, ANGLE_MAX)
    } else {
        fallback
    }
}

inventory::submit! {
    ModuleFactoryEntry {
        type_name: DirectionalLight::TYPE_NAME,
        title: DIRECTIONAL_LIGHT_MODULE_TITLE,
        tooltip: "Drag the compass to aim the beam; range and cone angle bound its illumination.",
        factory: || Box::new(
            CollapsibleComponentModule::new(DirectionalLightModule::default())
                .with_title(DIRECTIONAL_LIGHT_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}

#[cfg(test)]
mod tests;
