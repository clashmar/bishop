use crate::app::EditorMode;
use crate::commands::game::EditWorldCmd;
use crate::commands::room::MoveRoomsCmd;
use crate::editor_assets::assets::{entry_icon, exit_icon, portal_icon, NavIconType};
use crate::editor_global::push_command;
use crate::gui::gui_constants;
use crate::gui::menu_bar::draw_top_panel_full;
use crate::shared::scene_ui::inspector::{
    InspectorContext, InspectorHostAction, InspectorWorldCycleDirection,
};
use crate::world::coord::{mouse_world_grid, mouse_world_pos, rect_from_points, snap_to_grid};
use crate::world::resolve_world_name;
use crate::world::world_editor_actions::snap_room_move_delta;
use crate::world::world_editor::{HOVER_LINE_THICKNESS, LINE_THICKNESS_MULTIPLIER, WorldEditor};
use bishop::prelude::*;
use engine_core::ecs::{CurrentRoom, Ecs, Entity, Transform, WorldEntry, WorldExit};
use std::collections::HashMap;
use engine_core::game::Game;
use engine_core::theme::with_theme;
use engine_core::ui::measure_text;
use engine_core::worlds::*;
use ::widgets::constants::layout;

const ROOM_LINE_INSET: f32 = 1.0;

impl WorldEditor {
    pub fn draw_rooms(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        rooms: &[Room],
        grid_size: f32,
    ) {
        for room in rooms {
            let rect = scaled_room_rect(room, grid_size);
            let inset = ROOM_LINE_INSET * grid_size;
            ctx.draw_rectangle_lines(
                rect.x + inset / 2.0,
                rect.y + inset / 2.0,
                rect.w - inset,
                rect.h - inset,
                LINE_THICKNESS_MULTIPLIER / camera.zoom.x,
                Color::BLUE,
            );
        }
    }

    pub(super) fn draw_exits(&self, ctx: &mut WgpuContext, rooms: &[Room], grid_size: f32) {
        for room in rooms {
            for exit in &room.exits {
                let exit_world_coord = (room.position / grid_size) + exit.position;
                let color = if exit.target_room_id.is_some() {
                    Color::GREEN
                } else {
                    Color::RED
                };
                self.draw_exit_marker(ctx, exit_world_coord, exit.direction, color, grid_size);
            }
        }
    }

    pub(super) fn draw_room_drag_preview(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        world: &World,
        grid_size: f32,
        nav_icons: &[(RoomId, Vec2, NavIconType)],
    ) {
        let Some((start, room_ids)) = self.room_drag_start.as_ref() else {
            return;
        };
        if !ctx.is_mouse_button_down(MouseButton::Left) {
            return;
        }
        let delta = snap_room_move_delta(mouse_world_pos(ctx, camera) - *start, grid_size);
        if delta == Vec2::ZERO {
            return;
        }
        let is_valid = MoveRoomsCmd::can_move(world, room_ids, delta);
        let fill = if is_valid {
            Color::GREEN.with_alpha(0.25)
        } else {
            Color::RED.with_alpha(0.3)
        };
        ctx.set_camera(camera);
        for room in world.rooms() {
            if !room_ids.contains(&room.id) {
                continue;
            }
            let rect = translated_preview_rect(room, delta, grid_size);
            ctx.draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
            let inset = ROOM_LINE_INSET * grid_size;
            ctx.draw_rectangle_lines(
                rect.x + inset / 2.0,
                rect.y + inset / 2.0,
                rect.w - inset,
                rect.h - inset,
                LINE_THICKNESS_MULTIPLIER / camera.zoom.x,
                Color::BLUE,
            );
        }
        self.draw_shifted_exits(ctx, world.rooms(), room_ids, delta, grid_size);
        let preview_nav_icons = nav_icons
            .iter()
            .filter(|(room_id, _, _)| room_ids.contains(room_id))
            .map(|(room_id, pos, icon_type)| (*room_id, *pos + delta, *icon_type))
            .collect::<Vec<_>>();
        draw_navigation_icons(ctx, &preview_nav_icons, grid_size);
        self.draw_room_names_at_offset(
            ctx,
            camera,
            world.rooms(),
            Some(room_ids),
            delta,
            grid_size,
        );
    }

    fn draw_shifted_exits(
        &self,
        ctx: &mut WgpuContext,
        rooms: &[Room],
        room_ids: &[RoomId],
        delta: Vec2,
        grid_size: f32,
    ) {
        for room in rooms {
            if !room_ids.contains(&room.id) {
                continue;
            }
            for exit in &room.exits {
                let exit_world_coord = ((room.position + delta) / grid_size) + exit.position;
                let color = if exit.target_room_id.is_some() {
                    Color::GREEN
                } else {
                    Color::RED
                };
                self.draw_exit_marker(ctx, exit_world_coord, exit.direction, color, grid_size);
            }
        }
    }

    pub(super) fn draw_selected_rooms(
        &self,
        ctx: &mut WgpuContext,
        rooms: &[Room],
        grid_size: f32,
    ) {
        for room in rooms {
            if !self.room_selection.contains(room.id) {
                continue;
            }
            let rect = scaled_room_rect(room, grid_size);
            let inset = ROOM_LINE_INSET * grid_size;
            let color = with_theme(|theme| {
                if self.room_selection.primary() == Some(room.id) {
                    theme.primary.with_alpha(0.35)
                } else {
                    theme.highlight.with_alpha(0.25)
                }
            });
            ctx.draw_rectangle(
                rect.x + inset / 2.0,
                rect.y + inset / 2.0,
                rect.w - inset,
                rect.h - inset,
                color,
            );
        }
    }

    pub(super) fn draw_hovered_room(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        rooms: &[Room],
        grid_size: f32,
    ) {
        let world_mouse = mouse_world_pos(ctx, camera);
        for room in rooms {
            let rect = scaled_room_rect(room, grid_size);
            if rect.contains(world_mouse) {
                let inset = ROOM_LINE_INSET * grid_size;
                let color = with_theme(|theme| theme.primary.with_alpha(0.5));
                ctx.draw_rectangle(
                    rect.x + inset / 2.0,
                    rect.y + inset / 2.0,
                    rect.w - inset,
                    rect.h - inset,
                    color,
                );
                break;
            }
        }
    }

    pub(super) fn draw_room_names(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        rooms: &[Room],
        grid_size: f32,
    ) {
        self.draw_room_names_at_offset(ctx, camera, rooms, None, Vec2::ZERO, grid_size);
    }

    fn draw_room_names_at_offset(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        rooms: &[Room],
        room_ids: Option<&[RoomId]>,
        delta: Vec2,
        grid_size: f32,
    ) {
        ctx.set_default_camera();

        for room in rooms {
            if room_ids.is_some_and(|room_ids| !room_ids.contains(&room.id)) {
                continue;
            }
            let mut rect = scaled_room_rect(room, grid_size);
            rect.x += delta.x;
            rect.y += delta.y;
            let screen_pos = camera.world_to_screen(
                rect.top_left() + rect.size() / 2.0,
                ctx.screen_width(),
                ctx.screen_height(),
            );
            let base_font_size: f32 = 40.0;
            let room_scale = (rect.w + rect.h) / 2.0 / 60.0;
            let zoom_factor = camera.zoom.x * 100.0;
            let raw_size = (base_font_size * room_scale * zoom_factor).clamp(10.0, 200.0);
            let font_size = snap_font_size(raw_size);
            let rotation = if rect.h > rect.w {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            let dims = ctx.measure_text(&room.name, font_size);
            let x = screen_pos.x - dims.width / 2.0;
            let y = screen_pos.y + dims.offset_y - dims.height / 2.0;
            ctx.draw_text_ex(
                &room.name,
                x,
                y,
                TextParams {
                    font_size: font_size as u16,
                    color: Color::BLACK,
                    rotation,
                    ..Default::default()
                },
            );
        }

        ctx.set_camera(camera);
    }

    pub(super) fn draw_placing_preview(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        rooms: &[Room],
        grid_size: f32,
    ) {
        if let (Some(start), Some(end)) = (self.placing_start, self.placing_end) {
            let (top_left, size) = rect_from_points(start, end);
            let color = if self.intersects_existing_room(rooms, top_left, size, grid_size) {
                with_theme(|t| t.danger.with_alpha(0.5))
            } else {
                with_theme(|t| t.accent.with_alpha(0.5))
            };
            let inset = ROOM_LINE_INSET * grid_size;
            ctx.draw_rectangle_lines(
                top_left.x * grid_size + inset / 2.0,
                top_left.y * grid_size + inset / 2.0,
                size.x * grid_size - inset,
                size.y * grid_size - inset,
                HOVER_LINE_THICKNESS / camera.zoom.x,
                color,
            );
        } else {
            let hover_tile = snap_to_grid(mouse_world_grid(ctx, camera, grid_size));
            let color =
                if self.intersects_existing_room(rooms, hover_tile, vec2(1.0, 1.0), grid_size) {
                    with_theme(|t| t.danger.with_alpha(0.5))
                } else {
                    with_theme(|t| t.accent.with_alpha(0.5))
                };
            ctx.draw_rectangle(
                hover_tile.x * grid_size,
                hover_tile.y * grid_size,
                grid_size,
                grid_size,
                color,
            );
        }
    }

    /// Draws the grid coordinate of the mouse position at the bottom of the screen.
    pub fn draw_coordinates(&self, ctx: &mut WgpuContext, camera: &Camera2D, grid_size: f32) {
        let world_grid = mouse_world_grid(ctx, camera, grid_size);
        let txt = format!("({:.0}, {:.0})", world_grid.x, world_grid.y);
        let txt_metrics = measure_text(ctx, &txt, layout::DEFAULT_FONT_SIZE_16);
        let margin = 10.0;
        let x = (ctx.screen_width() - txt_metrics.width) / 2.0;
        let y = ctx.screen_height() - margin;
        ctx.draw_text(&txt, x, y, layout::DEFAULT_FONT_SIZE_16, Color::BLACK);
    }

    pub(super) fn draw_ui(
        &mut self, 
        ctx: &mut WgpuContext, 
        camera: &Camera2D, 
        game: &mut Game, 
        world_id: WorldId
    ) {
        self.active_rects.clear();

        ctx.set_default_camera();

        self.register_rect(draw_top_panel_full(ctx));

        if self.mode_selector.draw(ctx).1 {
            self.mode = self.mode_selector.current;
        }
        self.mode_selector.draw_tooltips(ctx);

        let inspector_rect = Rect::new(
            ctx.screen_width() - gui_constants::inspector::WIDTH,
            0.0,
            gui_constants::inspector::WIDTH,
            ctx.screen_height(),
        );
        self.inspector.set_rect(inspector_rect);

        if let Some(world) = game.get_world(world_id) {
            let existing_ids = world.rooms().iter().map(|room| room.id).collect();
            self.room_selection.retain_existing_ids(&existing_ids);
        } else {
            self.room_selection.clear();
        }
        let selected_room_ids = self.room_selection.selected_ids().collect::<Vec<_>>();
        let cycle_room_count = if self.room_selection.primary().is_some() {
            game.get_world(world_id).map_or(0, |world| world.rooms().len())
        } else {
            0
        };
        self.inspector.set_cycle_world_count(cycle_room_count);
        let inspector_context = InspectorContext {
            command_mode: EditorMode::World(world_id),
            show_linked_prefab_metadata: false,
            copy_selection_handled_by_host: false,
            hide_room_only_components: true,
            selected_create_parent: None,
            game_name: None,
            start_world_id: None,
            game_default_font: None,
            event_tags: Vec::new(),
            room_zone_tool_active: false,
            room_zones_visible: false,
        };
        let inspector_output = {
            let mut game_ctx = game.ctx_mut();
            if let Some(primary_room_id) = self.room_selection.primary() {
                self.inspector
                    .select_world_room(primary_room_id, selected_room_ids);
                self.inspector
                    .draw_active_pane(ctx, &mut game_ctx, &inspector_context)
            } else {
                self.inspector
                    .draw_world_pane(ctx, &mut game_ctx, &inspector_context)
            }
        };

        if let Some(direction) = inspector_output.world_cycle_direction {
            let room_order = game
                .get_world(world_id)
                .map(|world| world.rooms().iter().map(|room| room.id).collect::<Vec<_>>())
                .unwrap_or_default();
            let forward = direction == InspectorWorldCycleDirection::Next;
            self.room_selection.cycle_primary(&room_order, forward);
        }

        if let Some(host_action) = inspector_output.host_action {
            match host_action {
                InspectorHostAction::RenameWorld(name) => {
                    let unique = resolve_world_name(game, world_id, &name);
                    push_command(Box::new(EditWorldCmd::new(world_id, Some(unique), None)));
                }
                InspectorHostAction::DeleteRooms(room_ids) => {
                    let mut game_ctx = game.ctx_mut();
                    self.delete_rooms(&mut game_ctx, room_ids);
                }
                InspectorHostAction::FocusWorldEditor(entity) => {
                    self.inspector.select_entity(entity);
                    let grid_size = game.get_world(world_id).map(|w| w.grid_size).unwrap_or(16.0);
                    if let Some(t) = game.ecs.get::<Transform>(entity).map(|t| t.position) {
                        self.pending_camera_focus = Some(snap_to_tile(t, grid_size));
                    }
                }
                _ => {}
            }
        }

        ctx.set_camera(camera);
    }
    fn draw_exit_marker(
        &self,
        ctx: &mut WgpuContext,
        exit_world_coord: Vec2,
        dir: ExitDirection,
        color: Color,
        grid_size: f32,
    ) {
        const THICKNESS: f32 = 2.0;
        let length = grid_size;
        let offset = 1.0;

        match dir {
            ExitDirection::Up => ctx.draw_rectangle(
                exit_world_coord.x * grid_size,
                exit_world_coord.y * grid_size + grid_size,
                length,
                THICKNESS,
                color,
            ),
            ExitDirection::Down => ctx.draw_rectangle(
                exit_world_coord.x * grid_size,
                exit_world_coord.y * grid_size - THICKNESS + offset,
                length,
                THICKNESS,
                color,
            ),
            ExitDirection::Left => ctx.draw_rectangle(
                (exit_world_coord.x + 1.0) * grid_size - offset,
                exit_world_coord.y * grid_size,
                THICKNESS,
                length,
                color,
            ),
            ExitDirection::Right => ctx.draw_rectangle(
                (exit_world_coord.x - 1.0) * grid_size + grid_size - THICKNESS + offset,
                exit_world_coord.y * grid_size,
                THICKNESS,
                length,
                color,
            ),
        }
    }
}

/// Returns the screen rect for a room scaled by grid_size.
pub(super) fn scaled_room_rect(room: &Room, grid_size: f32) -> Rect {
    let size = room.size;
    Rect::new(
        room.position.x,
        room.position.y,
        size.x * grid_size,
        size.y * grid_size,
    )
}

fn translated_preview_rect(room: &Room, delta: Vec2, grid_size: f32) -> Rect {
    let mut rect = scaled_room_rect(room, grid_size);
    rect.x += delta.x;
    rect.y += delta.y;
    rect
}

/// Collects navigation icon positions from the ECS.
pub(super) fn collect_nav_icons(
    ecs: &Ecs,
    room_map: &HashMap<RoomId, Vec2>,
    grid_size: f32,
) -> Vec<(RoomId, Vec2, NavIconType)> {
    let mut entities: Vec<(Entity, NavIconType)> = Vec::new();

    for (entity, _) in ecs.get_store::<WorldEntry>().data.iter() {
        let icon_type = if ecs.has::<WorldExit>(*entity) {
            NavIconType::Portal
        } else {
            NavIconType::Entry
        };
        entities.push((*entity, icon_type));
    }

    for (entity, _) in ecs.get_store::<WorldExit>().data.iter() {
        if !ecs.has::<WorldEntry>(*entity) {
            entities.push((*entity, NavIconType::Exit));
        }
    }

    entities
        .iter()
        .filter_map(|(entity, icon_type)| {
            let room_id = ecs.get::<CurrentRoom>(*entity)?.room_id;
            room_map.get(&room_id)?;
            let t = ecs
                .get::<Transform>(*entity)
                .map(|t| t.position)
                .unwrap_or_default();
            Some((room_id, snap_to_tile(t, grid_size), *icon_type))
        })
        .collect()
}

/// Draws navigation icons at their world-canvas positions, sized one grid square.
pub(super) fn draw_navigation_icons(
    ctx: &mut WgpuContext,
    nav_icons: &[(RoomId, Vec2, NavIconType)],
    grid_size: f32,
) {
    draw_navigation_icons_with_tint(ctx, nav_icons, grid_size, Color::WHITE);
}

fn draw_navigation_icons_with_tint(
    ctx: &mut WgpuContext,
    nav_icons: &[(RoomId, Vec2, NavIconType)],
    grid_size: f32,
    tint: Color,
) {
    for &(_, pos, icon_type) in nav_icons {
        let icon = match icon_type {
            NavIconType::Entry => entry_icon(),
            NavIconType::Exit => exit_icon(),
            NavIconType::Portal => portal_icon(),
        };
        ctx.draw_texture_ex(
            icon,
            pos.x,
            pos.y,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(grid_size, grid_size)),
                ..Default::default()
            },
        );
    }
}

/// Snaps a world-space pixel position to the top-left of the tile it occupies.
pub(super) fn snap_to_tile(pos: Vec2, grid_size: f32) -> Vec2 {
    Vec2::new(
        (pos.x / grid_size).floor() * grid_size,
        ((pos.y - 1.0) / grid_size).floor() * grid_size,
    )
}

#[cfg(test)]
mod tests {
    use super::translated_preview_rect;
    use bishop::prelude::{Rect, Vec2};
    use engine_core::worlds::Room;

    #[test]
    fn translated_preview_rect_preserves_room_size_and_applies_group_delta() {
        let room = Room {
            position: Vec2::new(16.0, 32.0),
            size: Vec2::new(2.0, 3.0),
            ..Room::default()
        };

        assert_eq!(
            translated_preview_rect(&room, Vec2::new(32.0, -16.0), 16.0),
            Rect::new(48.0, 16.0, 32.0, 48.0)
        );
    }
}

