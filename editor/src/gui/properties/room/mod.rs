pub mod ambient_module;
pub mod room_audio_source_module;
pub mod room_layers_module;
pub mod room_name_module;
pub mod room_script_module;
pub mod room_tags_module;

use bishop::prelude::*;
use engine_core::ui::{measure_text};
use ::widgets::constants::layout;

use crate::commands::room::{EditRoomTagsCmd, RenameRoomCmd};
use crate::gui::field_layout::INSPECTOR_CONTENT_INSET;
use crate::editor_global::push_command;
use super::collapsible::CollapsiblePropertyModule;
use super::PropertyModule;
use crate::gui::gui_constants::{self, BTN_HEIGHT};
use crate::gui::menu_bar::menu_button;
use crate::shared::scene_ui::inspector::InspectorContent;
use crate::shared::scene_ui::inspector::{
    CreateRequest, InspectorContext, InspectorHostAction, InspectorOutput,
};
use engine_core::game::GameCtxMut;
use engine_core::worlds::room::Room;
use engine_core::worlds::RoomId;

/// Editable properties for the current or selected room.
pub struct RoomProperties {
    pub modules: Vec<Box<dyn PropertyModule<Room>>>,
    world_target_room_id: Option<RoomId>,
    selected_world_room_ids: Vec<RoomId>,
}

impl RoomProperties {
    /// Creates a new room properties pane.
    pub fn new() -> Self {
        Self {
            modules: vec![
                Box::new(CollapsiblePropertyModule::new(ambient_module::RoomAmbientModule::new())),
                Box::new(CollapsiblePropertyModule::new(room_name_module::RoomNameModule::new())),
                Box::new(CollapsiblePropertyModule::new(room_script_module::RoomScriptModule::new())),
                Box::new(CollapsiblePropertyModule::new(room_audio_source_module::RoomAudioSourceModule::new())),
                Box::new(CollapsiblePropertyModule::new(room_layers_module::RoomLayersModule::new())),
                Box::new(CollapsiblePropertyModule::new(room_tags_module::RoomTagsModule::for_room())),
            ],
            world_target_room_id: None,
            selected_world_room_ids: Vec::new(),
        }
    }

    pub(crate) fn set_world_selection(
        &mut self,
        primary_room_id: RoomId,
        selected_room_ids: Vec<RoomId>,
    ) {
        self.world_target_room_id = Some(primary_room_id);
        self.selected_world_room_ids = selected_room_ids;
    }

    pub(crate) fn clear_world_selection(&mut self) {
        self.world_target_room_id = None;
        self.selected_world_room_ids.clear();
    }

    fn target_room<'a>(&self, world: &'a engine_core::worlds::World) -> Option<&'a Room> {
        match self.world_target_room_id {
            Some(room_id) => world.get_room(room_id),
            None => world.current_room(),
        }
    }

    /// Collapses every collapsible room property module.
    pub fn collapse_all(&mut self) {
        for module in &mut self.modules {
            module.set_expanded(false);
        }
    }
}

impl InspectorContent for RoomProperties {
    fn header_height(&self) -> f32 {
        gui_constants::inspector::HEADER_HEIGHT
    }

    fn has_collapsible_modules(&self) -> bool {
        self.modules
            .iter()
            .any(|module| module.expansion_state().is_some())
    }

    fn collapse_all(&mut self) {
        RoomProperties::collapse_all(self);
    }

    fn draw_header(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        blocked: bool,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> InspectorOutput {
        let mut output = InspectorOutput::default();

        const BTN_MARGIN: f32 = 10.0;
        let button_y = rect.y + gui_constants::inspector::HEADER_BUTTON_Y;
        if self.world_target_room_id.is_some() {
            let delete_label = "-Room";
            let delete_width =
                measure_text(ctx, delete_label, layout::HEADER_FONT_SIZE_20).width
                    + layout::WIDGET_PADDING * 2.0;
            let delete_btn = Rect::new(
                rect.x + rect.w - delete_width - BTN_MARGIN,
                button_y,
                delete_width,
                BTN_HEIGHT,
            );
            if !self.selected_world_room_ids.is_empty()
                && menu_button(ctx, delete_btn, delete_label, false, blocked)
            {
                output.host_action = Some(InspectorHostAction::DeleteRooms(
                    self.selected_world_room_ids.clone(),
                ));
            }
        } else {
            let create_label = "+Entity";
            let cam_label = "+Cam";
            let txt_create = measure_text(ctx, create_label, layout::HEADER_FONT_SIZE_20);
            let txt_cam = measure_text(ctx, cam_label, layout::HEADER_FONT_SIZE_20);
            let create_btn_w = txt_create.width + layout::WIDGET_PADDING * 2.0;
            let cam_btn_w = txt_cam.width + layout::WIDGET_PADDING * 2.0;
            let create_btn = Rect::new(
                rect.x + rect.w - create_btn_w - BTN_MARGIN,
                button_y,
                create_btn_w,
                BTN_HEIGHT,
            );
            let cam_btn = Rect::new(
                create_btn.x - layout::WIDGET_SPACING - cam_btn_w,
                create_btn.y,
                cam_btn_w,
                BTN_HEIGHT,
            );

            if menu_button(ctx, cam_btn, cam_label, false, blocked) {
                if let Some(world) = game_ctx.world.as_deref() {
                    output.create_camera_request = Some(world.grid_size);
                }
            }
            if menu_button(ctx, create_btn, create_label, false, blocked) {
                output.create_request = Some(CreateRequest { parent: None });
            }
        }

        output
    }

    fn draw_modules(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        blocked: bool,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> InspectorOutput {
        let mut output = InspectorOutput::default();
        let Some((world_id, room)) = game_ctx.world.as_deref().and_then(|world| {
            self.target_room(world).map(|room| (world.id, room.clone()))
        }) else {
            return output;
        };

        let original_tags = room.tags.clone();
        let original_name = room.name.clone();
        let mut edited_room = room;
        let mut y = rect.y + INSPECTOR_CONTENT_INSET;
        for module in &mut self.modules {
            module.set_input_blocked(blocked);
            if module.visible(&edited_room, game_ctx) {
                let h = module.height();
                let sub_rect = Rect::new(
                    rect.x + INSPECTOR_CONTENT_INSET,
                    y,
                    rect.w - INSPECTOR_CONTENT_INSET * 2.0,
                    h,
                );
                let previous_expansion = module.expansion_state();
                module.draw(ctx, sub_rect, &mut edited_room, game_ctx, _insp_ctx);
                if output.expanded_module_rect.is_none() {
                    output.expanded_module_rect =
                        module.expansion_reveal_rect(previous_expansion, sub_rect);
                }
                if output.host_action.is_none() {
                    output.host_action = module.take_host_action();
                }
                y += h + layout::WIDGET_SPACING;
            }
        }

        let tags_changed = original_tags != edited_room.tags;
        let name_changed = original_name != edited_room.name;

        if let Some(world) = game_ctx.world.as_deref_mut() {
            let room = match self.world_target_room_id {
                Some(room_id) => world.rooms_mut().iter_mut().find(|room| room.id == room_id),
                None => world.current_room_mut(),
            };
            if let Some(room) = room {
                copy_ambient_preview(room, &edited_room);
            }
        }

        if name_changed {
            push_command(Box::new(RenameRoomCmd::new(
                world_id,
                edited_room.id,
                edited_room.name.clone(),
            )));
        }

        if tags_changed {
            let room_id = edited_room.id;
            push_command(Box::new(EditRoomTagsCmd::new(
                world_id,
                room_id,
                original_tags,
                edited_room.tags,
            )));
        }

        output.refresh_event_tags = tags_changed;
        output
    }

    fn total_content_height(
        &self,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> f32 {
        let Some(world) = game_ctx.world.as_deref() else {
            return 0.0;
        };
        let Some(room) = self.target_room(world) else {
            return 0.0;
        };

        let mut h = 0.0;
        for module in &self.modules {
            if module.visible(room, game_ctx) {
                h += module.height() + layout::WIDGET_SPACING;
            }
        }
        if h > 0.0 {
            h -= layout::WIDGET_SPACING;
        }
        h + 20.0
    }
}

fn copy_ambient_preview(room: &mut Room, edited_room: &Room) {
    room.ambient_color = edited_room.ambient_color;
    room.darkness = edited_room.darkness;
    room.exposure = edited_room.exposure;
    room.directional_light = edited_room.directional_light;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_selection_targets_primary_room_without_changing_current_room() {
        let current_room_id = RoomId(1);
        let selected_room_id = RoomId(2);
        let mut world = engine_core::worlds::World::from_rooms(
            engine_core::worlds::WorldId(1),
            "test".to_owned(),
            vec![
                Room {
                    id: current_room_id,
                    name: "Current".to_owned(),
                    ..Room::default()
                },
                Room {
                    id: selected_room_id,
                    name: "Selected".to_owned(),
                    ..Room::default()
                },
            ],
            16.0,
        );
        world.current_room_id = Some(current_room_id);
        let mut properties = RoomProperties::new();
        properties.set_world_selection(selected_room_id, vec![selected_room_id]);

        assert_eq!(
            properties.target_room(&world).map(|room| room.id),
            Some(selected_room_id)
        );
        assert_eq!(world.current_room_id, Some(current_room_id));

        properties.clear_world_selection();
        assert_eq!(
            properties.target_room(&world).map(|room| room.id),
            Some(current_room_id)
        );
    }

    #[test]
    fn ambient_module_is_part_of_room_properties() {
        let properties = RoomProperties::new();

        assert!(properties
            .modules
            .iter()
            .any(|module| module.title() == ambient_module::ROOM_AMBIENT_MODULE_TITLE));
    }

    #[test]
    fn ambient_preview_persists_color_alpha_darkness_and_exposure() {
        let mut room = Room {
            ambient_color: Color::new(0.2, 0.3, 0.4, 0.25),
            darkness: 0.2,
            exposure: 0.8,
            ..Room::default()
        };
        let edited_room = Room {
            ambient_color: Color::new(0.7, 0.5, 0.1, 0.6),
            darkness: 0.65,
            exposure: 2.5,
            ..room.clone()
        };

        copy_ambient_preview(&mut room, &edited_room);

        assert_eq!(room.ambient_color, edited_room.ambient_color);
        assert_eq!(room.darkness, 0.65);
        assert_eq!(room.exposure, 2.5);
    }

    #[test]
    fn ambient_preview_persists_room_directional_settings() {
        let mut room = Room::default();
        let edited_room = Room {
            directional_light: engine_core::worlds::RoomDirectionalLight {
                enabled: true,
                direction: Vec2::Y,
                settings: engine_core::ecs::LightSettings {
                    intensity: 3.0,
                    ..Default::default()
                },
                shadow: engine_core::ecs::ShadowSettings {
                    softness: 2.0,
                    ..engine_core::ecs::ShadowSettings::default()
                },
            },
            ..room.clone()
        };

        copy_ambient_preview(&mut room, &edited_room);

        assert!(room.directional_light.enabled);
        assert_eq!(room.directional_light.direction, Vec2::Y);
        assert_eq!(room.directional_light.settings.intensity, 3.0);
        assert_eq!(room.directional_light.shadow.softness, 2.0);
    }

    #[test]
    fn collapse_all_collapses_every_room_module() {
        let mut properties = RoomProperties::new();
        assert!(!properties.modules.is_empty());

        properties.collapse_all();

        assert!(properties
            .modules
            .iter()
            .all(|module| module.expansion_state() == Some(false)));
    }
}
