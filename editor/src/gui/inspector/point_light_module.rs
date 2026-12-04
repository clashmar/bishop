use std::cell::Cell;

use bishop::prelude::{Rect, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, TOP_PADDING, draw_float_slider, draw_label,
};
use crate::gui::inspector::light_settings::LightSettingsControls;
use crate::gui::inspector::shadow_settings::ShadowSettingsSection;
use engine_core::ecs::{
    components::PointLight,
    inspector::{
        factory::ModuleFactoryEntry,
        layout::InspectorBodyLayout,
        module::{CollapsibleComponentModule, InspectorModule},
    },
    Ecs, Entity,
};
use engine_core::game::GameCtxMut;
use widgets::WidgetId;

/// Title for the point-light inspector module.
pub const POINT_LIGHT_MODULE_TITLE: &str = "Point Light";

const RADIUS_MAX: f32 = 256.0;
const ATTENUATION_MAX: f32 = 10.0;

/// Edits point-light settings in the entity inspector.
#[derive(Default)]
pub struct PointLightModule {
    settings_controls: LightSettingsControls,
    radius_id: WidgetId,
    radius_slider_id: WidgetId,
    attenuation_id: WidgetId,
    attenuation_slider_id: WidgetId,
    shadow_section: ShadowSettingsSection,
    was_editing: Cell<bool>,
}

impl InspectorModule for PointLightModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(PointLight::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        let Some(light) = ecs.get::<PointLight>(entity) else {
            return false;
        };
        self.settings_controls.sync(&light.settings);
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        Ecs::remove_component::<PointLight>(game_ctx, entity);
    }

    fn was_input_active(&self) -> bool {
        self.was_editing.get() || self.settings_controls.was_input_active()
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(self.settings_controls.rows() + 2 + self.shadow_section.rows(), FIELD_GAP)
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
        let Some(light) = game_ctx.ecs.get_mut::<PointLight>(entity) else {
            return;
        };

        let mut y = self.settings_controls.draw(
            ctx,
            blocked,
            rect,
            rect.y + TOP_PADDING,
            &mut light.settings,
        );

        draw_label(ctx, "Radius:", rect, y);
        let (radius, radius_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.radius_id,
            self.radius_slider_id,
            light.radius,
            RADIUS_MAX,
            1,
        );
        if radius_active {
            light.radius = radius.max(0.1);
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
        type_name: PointLight::TYPE_NAME,
        title: POINT_LIGHT_MODULE_TITLE,
        tooltip: "Configures point-light range, falloff, common lighting, and shadow settings.",
        factory: || Box::new(
            CollapsibleComponentModule::new(PointLightModule::default())
                .with_title(POINT_LIGHT_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{POINT_LIGHT_MODULE_TITLE, PointLightModule};
    use engine_core::ecs::PointLight;
    use engine_core::ecs::inspector::factory::MODULES;
    use engine_core::ecs::inspector::module::InspectorModule;

    #[test]
    fn light_inspector_point_light_uses_one_registered_removable_custom_inspector() {
        let entries = MODULES
            .iter()
            .filter(|entry| entry.type_name == PointLight::TYPE_NAME)
            .collect::<Vec<_>>();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, POINT_LIGHT_MODULE_TITLE);
        assert_eq!(
            (entries[0].factory)().body_layout(),
            PointLightModule::default().body_layout()
        );

        let module = PointLightModule::default();
        assert_eq!(module.undo_component_type(), Some(PointLight::TYPE_NAME));
        assert!(module.removable());
    }
}
