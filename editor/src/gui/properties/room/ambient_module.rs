use std::cell::Cell;

use super::super::PropertyModule;
use crate::commands::room::{RoomAmbientSettings, SetRoomAmbientCmd};
use crate::editor_global::push_command;
use crate::gui::directional_light_control::{
    DIRECTION_CONTROL_HEIGHT, DirectionControl,
};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, LABEL_WIDTH, TOP_PADDING, draw_label, field_rect,
    normalized_slider_value, numeric_slider_rects,
};
use crate::gui::inspector::light_settings::LightSettingsControls;
use crate::gui::inspector::shadow_settings::ShadowSettingsSection;
use crate::shared::scene_ui::inspector::InspectorContext;
use bishop::prelude::{Rect, WgpuContext};
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::game::GameCtxMut;
use engine_core::worlds::room::Room;
use engine_core::worlds::{RoomId, WorldId};
use widgets::{
    Checkbox, ColorInput, ColorInputEdit, InputCommit, NumberInput, Slider, SliderState, Widget,
    WidgetId, constants::layout, number_input_reset,
};

/// Title for the room ambient property module.
pub const ROOM_AMBIENT_MODULE_TITLE: &str = "Ambient";

const DARKNESS_MAX: f32 = 1.0;
const EXPOSURE_MAX: f32 = 4.0;

/// Authors ambient and room-wide Directional settings.
#[derive(Default)]
pub struct RoomAmbientModule {
    darkness_id: WidgetId,
    darkness_slider_id: WidgetId,
    color_id: WidgetId,
    exposure_id: WidgetId,
    exposure_slider_id: WidgetId,
    directional_angle_id: WidgetId,
    direction_control: DirectionControl,
    settings_controls: LightSettingsControls,
    shadow_section: ShadowSettingsSection,
    directional_enabled: Cell<bool>,
    directional_edit_start: Option<RoomAmbientSettings>,
    directional_was_editing: bool,
    directional_edit_target: Option<(WorldId, RoomId)>,
    input_blocked: bool,
}

impl RoomAmbientModule {
    /// Creates a room ambient property module.
    pub fn new() -> Self {
        Self::default()
    }
}

impl RoomAmbientModule {
    fn sync_layout(&self, room: &Room) {
        self.directional_enabled.set(room.directional_light.enabled);
        self.settings_controls.sync(&room.directional_light.settings);
    }
}

impl PropertyModule<Room> for RoomAmbientModule {
    fn set_input_blocked(&mut self, blocked: bool) {
        if blocked && !self.input_blocked {
            number_input_reset(self.darkness_id);
            number_input_reset(self.exposure_id);
        }
        self.input_blocked = blocked;
    }

    fn visible(&self, room: &Room, _game_ctx: &GameCtxMut) -> bool {
        self.sync_layout(room);
        true
    }

    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        room: &mut Room,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) {
        let Some(world_id) = game_ctx.world.as_deref().map(|world| world.id) else {
            return;
        };

        let edit_target = (world_id, room.id);
        if self.directional_edit_target != Some(edit_target) {
            self.direction_control.reset(self.directional_angle_id);
            self.directional_edit_start = None;
            self.directional_was_editing = false;
            self.directional_edit_target = Some(edit_target);
        }

        let old_settings = RoomAmbientSettings {
            darkness: room.darkness,
            color: room.ambient_color,
            exposure: room.exposure,
            directional_light: room.directional_light,
        };
        let mut command_old_settings = old_settings;
        let mut new_settings = old_settings;
        let mut command_needed = false;
        let mut y = rect.y + TOP_PADDING;

        draw_label(ctx, "Darkness:", rect, y);
        let darkness_value = normalized_slider_value(room.darkness, 0.0, DARKNESS_MAX, 2);
        let (input_rect, slider_rect) = numeric_slider_rects(rect, y);
        let (darkness, darkness_commit) = NumberInput::new(
            self.darkness_id,
            input_rect,
            darkness_value,
        )
        .min(0.0)
        .max(DARKNESS_MAX)
        .blocked(self.input_blocked)
        .show(ctx);
        let (darkness_slider, darkness_slider_state) = Slider::new(
            self.darkness_slider_id,
            slider_rect,
            0.0,
            DARKNESS_MAX,
            darkness_value,
        )
        .blocked(self.input_blocked)
        .show(ctx);
        if darkness_commit == InputCommit::Committed {
            new_settings.darkness = normalized_slider_value(darkness, 0.0, DARKNESS_MAX, 2);
            command_needed = true;
        }
        match darkness_slider_state {
            SliderState::Previewing => {
                let preview = normalized_slider_value(darkness_slider, 0.0, DARKNESS_MAX, 2);
                room.darkness = preview;
                new_settings.darkness = preview;
            }
            SliderState::Committed { initial_value } => {
                command_old_settings.darkness =
                    normalized_slider_value(initial_value, 0.0, DARKNESS_MAX, 2);
                new_settings.darkness =
                    normalized_slider_value(darkness_slider, 0.0, DARKNESS_MAX, 2);
                command_needed = true;
            }
            SliderState::Unchanged => {}
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Color:", rect, y);
        let (color_response, color_commit) = ColorInput::new(
            self.color_id,
            field_rect(rect, y),
            room.ambient_color,
        )
        .blocked(self.input_blocked)
        .show_with_commit(ctx);
        match color_response.edit {
            ColorInputEdit::Preview { initial } => {
                room.ambient_color = color_response.color;
                command_old_settings.color = initial;
                new_settings.color = color_response.color;
            }
            ColorInputEdit::Commit { initial } => {
                room.ambient_color = color_response.color;
                command_old_settings.color = initial;
                new_settings.color = color_response.color;
                command_needed = true;
            }
            ColorInputEdit::Cancel { initial } => {
                room.ambient_color = initial;
                command_old_settings.color = initial;
                new_settings.color = initial;
            }
            ColorInputEdit::None if color_commit == InputCommit::Committed => {
                new_settings.color = color_response.color;
                command_needed = true;
            }
            ColorInputEdit::None => {}
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Exposure:", rect, y);
        let exposure_value = normalized_slider_value(room.exposure, 0.0, EXPOSURE_MAX, 2);
        let (input_rect, slider_rect) = numeric_slider_rects(rect, y);
        let (exposure, exposure_commit) = NumberInput::new(
            self.exposure_id,
            input_rect,
            exposure_value,
        )
        .min(0.0)
        .max(EXPOSURE_MAX)
        .blocked(self.input_blocked)
        .show(ctx);
        let (exposure_slider, exposure_slider_state) = Slider::new(
            self.exposure_slider_id,
            slider_rect,
            0.0,
            EXPOSURE_MAX,
            exposure_value,
        )
        .blocked(self.input_blocked)
        .show(ctx);
        if exposure_commit == InputCommit::Committed {
            new_settings.exposure = normalized_slider_value(exposure, 0.0, EXPOSURE_MAX, 2);
            command_needed = true;
        }
        match exposure_slider_state {
            SliderState::Previewing => {
                let preview = normalized_slider_value(exposure_slider, 0.0, EXPOSURE_MAX, 2);
                room.exposure = preview;
                new_settings.exposure = preview;
            }
            SliderState::Committed { initial_value } => {
                command_old_settings.exposure =
                    normalized_slider_value(initial_value, 0.0, EXPOSURE_MAX, 2);
                new_settings.exposure =
                    normalized_slider_value(exposure_slider, 0.0, EXPOSURE_MAX, 2);
                command_needed = true;
            }
            SliderState::Unchanged => {}
        }

        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Directional:", rect, y);
        let mut directional_enabled = room.directional_light.enabled;
        let conditional_controls_visible = directional_enabled;
        let checkbox_rect = Rect::new(
            rect.x + LABEL_WIDTH,
            y + (FIELD_HEIGHT - layout::DEFAULT_CHECKBOX_DIMS) * 0.5,
            layout::DEFAULT_CHECKBOX_DIMS,
            layout::DEFAULT_CHECKBOX_DIMS,
        );
        let directional_toggled = Checkbox::new(checkbox_rect, &mut directional_enabled)
            .blocked(self.input_blocked)
            .show(ctx);
        if directional_toggled && !directional_enabled {
            self.direction_control.reset(self.directional_angle_id);
        }
        if directional_toggled {
            new_settings.directional_light.enabled = directional_enabled;
            command_needed = true;
        }
        self.directional_enabled.set(directional_enabled);
        y += FIELD_HEIGHT + FIELD_GAP;

        let mut direction_committed = false;
        let mut directional_controls_active = false;
        if directional_enabled && conditional_controls_visible {
            let direction_edit = self.direction_control.draw(
                ctx,
                self.input_blocked,
                rect,
                y,
                new_settings.directional_light.direction,
                self.directional_angle_id,
            );
            new_settings.directional_light.direction = direction_edit.direction;
            direction_committed = direction_edit.committed;
            y += DIRECTION_CONTROL_HEIGHT + FIELD_GAP;

            let mut light_settings = new_settings.directional_light.all_visible_settings();
            y = self.settings_controls.draw_without_scope(
                ctx,
                self.input_blocked,
                rect,
                y,
                &mut light_settings,
            );
            new_settings.directional_light.settings = light_settings;
            let settings_active = self.settings_controls.was_input_active();
            let shadow_active = self.shadow_section.draw(
                ctx,
                self.input_blocked,
                rect,
                y,
                &mut new_settings.directional_light.shadow,
            );
            let direction_active = direction_edit.editing;
            directional_controls_active = direction_active || settings_active || shadow_active;

            if direction_edit.cancelled {
                if let Some(initial) = self.directional_edit_start.take() {
                    new_settings.directional_light = initial.directional_light;
                }
                self.directional_was_editing = false;
                directional_controls_active = false;
            } else if directional_controls_active && self.directional_edit_start.is_none() {
                self.directional_edit_start = Some(old_settings);
            }
        }

        if !directional_enabled && self.directional_edit_start.is_some() {
            command_old_settings = self.directional_edit_start.take().unwrap_or(old_settings);
            self.directional_was_editing = false;
            command_needed = true;
        } else if directional_controls_active {
            self.directional_was_editing = true;
        } else if self.directional_was_editing || direction_committed {
            command_old_settings = self.directional_edit_start.take().unwrap_or(old_settings);
            self.directional_was_editing = false;
            command_needed = true;
        }

        room.directional_light = new_settings.directional_light;

        if command_needed && new_settings != command_old_settings {
            push_command(Box::new(SetRoomAmbientCmd::new(
                world_id,
                room.id,
                command_old_settings,
                new_settings,
            )));
        }
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        let layout = InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(4, FIELD_GAP);
        if !self.directional_enabled.get() {
            return layout.bottom_gutter(BOTTOM_GUTTER);
        }
        layout
            .gap(FIELD_GAP)
            .block(DIRECTION_CONTROL_HEIGHT)
            .gap(FIELD_GAP)
            .rows(self.settings_controls.rows_without_scope(), FIELD_GAP)
            .gap(FIELD_GAP)
            .rows(self.shadow_section.rows(), FIELD_GAP)
            .bottom_gutter(BOTTOM_GUTTER)
    }

    fn title(&self) -> &str {
        ROOM_AMBIENT_MODULE_TITLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::ecs::components::LightStyle;

    #[test]
    fn ambient_body_layout_shows_directional_controls_only_when_enabled() {
        let module = RoomAmbientModule::default();
        let mut room = Room::default();
        room.directional_light.settings.style = LightStyle::Smooth;
        module.sync_layout(&room);
        let disabled_height = module.body_layout().height();

        room.directional_light.enabled = true;
        module.sync_layout(&room);
        let smooth_height = module.body_layout().height();
        room.directional_light.settings.style = LightStyle::Pixel;
        module.sync_layout(&room);
        let pixel_height = module.body_layout().height();

        assert!(smooth_height > disabled_height);
        assert_eq!(pixel_height - smooth_height, FIELD_HEIGHT + FIELD_GAP);
    }
}
