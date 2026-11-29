use std::cell::Cell;

use bishop::prelude::{Rect, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, TOP_PADDING, draw_label,
    draw_vector2_input,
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

pub const DIRECTIONAL_LIGHT_MODULE_TITLE: &str = "Directional Light";

#[derive(Default)]
pub struct DirectionalLightModule {
    settings_controls: LightSettingsControls,
    direction_ids: (WidgetId, WidgetId),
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
            .rows(self.settings_controls.rows() + 1 + self.shadow_controls.rows(), FIELD_GAP)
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

        if self
            .shadow_controls
            .draw(ctx, blocked, rect, y, &mut light.shadow)
        {
            self.was_editing.set(true);
        }
    }
}

inventory::submit! {
    ModuleFactoryEntry {
        type_name: DirectionalLight::TYPE_NAME,
        title: DIRECTIONAL_LIGHT_MODULE_TITLE,
        tooltip: "Configures directional-light orientation, common lighting, and shadows.",
        factory: || Box::new(
            CollapsibleComponentModule::new(DirectionalLightModule::default())
                .with_title(DIRECTIONAL_LIGHT_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}

#[cfg(test)]
mod tests;
