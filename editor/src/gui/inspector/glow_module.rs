use std::cell::Cell;

use bishop::prelude::{Rect, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, TOP_PADDING, draw_float_slider, draw_label,
};
use crate::gui::inspector::light_settings::LightSettingsControls;
use engine_core::ecs::{
    components::Glow,
    inspector::{
        factory::ModuleFactoryEntry,
        layout::InspectorBodyLayout,
        module::{CollapsibleComponentModule, InspectorModule},
    },
    Ecs, Entity,
};
use engine_core::game::GameCtxMut;
use widgets::WidgetId;

/// Title shown for the Glow component inspector.
pub const GLOW_MODULE_TITLE: &str = "Glow";

const HALO_SPREAD_MAX: f32 = 256.0;

/// Edits sprite-shaped emission settings.
#[derive(Default)]
pub struct GlowModule {
    settings_controls: LightSettingsControls,
    halo_spread_id: WidgetId,
    halo_spread_slider_id: WidgetId,
    was_editing: Cell<bool>,
}

impl InspectorModule for GlowModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(Glow::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        let Some(glow) = ecs.get::<Glow>(entity) else {
            return false;
        };
        self.settings_controls.sync(&glow.settings);
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        Ecs::remove_component::<Glow>(game_ctx, entity);
    }

    fn was_input_active(&self) -> bool {
        self.was_editing.get() || self.settings_controls.was_input_active()
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(self.settings_controls.rows() + 1, FIELD_GAP)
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
        let Some(glow) = game_ctx.ecs.get_mut::<Glow>(entity) else {
            return;
        };
        let y = self.settings_controls.draw(
            ctx,
            blocked,
            rect,
            rect.y + TOP_PADDING,
            &mut glow.settings,
        );

        draw_label(ctx, "Halo Spread:", rect, y);
        let (halo_spread, spread_active) = draw_float_slider(
            ctx,
            blocked,
            rect,
            y,
            self.halo_spread_id,
            self.halo_spread_slider_id,
            glow.halo_spread,
            HALO_SPREAD_MAX,
            1,
        );
        if spread_active {
            glow.halo_spread = halo_spread;
            self.was_editing.set(true);
        }
        glow.normalize_settings();
    }
}

inventory::submit! {
    ModuleFactoryEntry {
        type_name: Glow::TYPE_NAME,
        title: GLOW_MODULE_TITLE,
        tooltip: "Configures sprite-shaped emission and common lighting settings.",
        factory: || Box::new(
            CollapsibleComponentModule::new(GlowModule::default())
                .with_title(GLOW_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{GLOW_MODULE_TITLE, GlowModule};
    use engine_core::ecs::components::Glow;
    use engine_core::ecs::inspector::factory::MODULES;
    use engine_core::ecs::inspector::module::InspectorModule;

    #[test]
    fn light_inspector_glow_uses_one_registered_removable_custom_inspector() {
        let entries = MODULES
            .iter()
            .filter(|entry| entry.type_name == Glow::TYPE_NAME)
            .collect::<Vec<_>>();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, GLOW_MODULE_TITLE);
        assert_eq!(
            (entries[0].factory)().body_layout(),
            GlowModule::default().body_layout()
        );

        let module = GlowModule::default();
        assert_eq!(module.undo_component_type(), Some(Glow::TYPE_NAME));
        assert!(module.removable());
    }
}
