use std::collections::HashMap;

use crate::app::EditorCameraController;
use crate::app::SubEditor;
use crate::canvas::grid;
use crate::canvas::grid_shader::GridRenderer;
use crate::editor_assets::assets::*;
use crate::gui::inspector::shell::Inspector;
use crate::gui::mode_selector::*;
use crate::shared::input::{canvas_blocked_by_global_ui, shortcuts_blocked};
use crate::world::coord::*;
use crate::world::origin_marker::draw_world_origin;
use crate::world::drawing::{collect_nav_icons, draw_navigation_icons, scaled_room_rect};
use crate::world::room_marquee::RoomMarquee;
use crate::world::room_selection::RoomSelection;
use bishop::prelude::*;
use engine_core::controls::Controls;
use engine_core::game::Game;
use engine_core::worlds::*;
use once_cell::sync::Lazy;
use strum::IntoEnumIterator;
use strum_macros::EnumIter;

pub const LINE_THICKNESS_MULTIPLIER: f32 = 0.005;
pub(super) const HOVER_LINE_THICKNESS: f32 = 0.01;

#[derive(Clone, Copy, PartialEq, EnumIter)]
pub enum WorldEditorMode {
    Select,
    New,
}

impl ModeInfo for WorldEditorMode {
    fn label(&self) -> &'static str {
        match self {
            WorldEditorMode::Select => "Select: S",
            WorldEditorMode::New => "New Room: N",
        }
    }
    fn icon(&self) -> &'static Texture2D {
        match self {
            WorldEditorMode::Select => select_icon(),
            WorldEditorMode::New => create_icon(),
        }
    }
    fn shortcut(self) -> Option<fn(&WgpuContext) -> bool> {
        match self {
            WorldEditorMode::Select => Some(Controls::s),
            WorldEditorMode::New => Some(Controls::n),
        }
    }
}

pub struct WorldEditor {
    pub(super) mode: WorldEditorMode,
    pub(super) mode_selector: ModeSelector<WorldEditorMode>,
    pub(super) active_rects: Vec<Rect>,
    pub(super) inspector: Inspector,
    show_grid: bool,
    pub(super) placing_start: Option<Vec2>,
    pub(super) placing_end: Option<Vec2>,
    pub(super) room_selection: RoomSelection,
    room_marquee: RoomMarquee,
    selection_world_id: Option<WorldId>,
    pub(super) room_drag_start: Option<(Vec2, Vec<RoomId>)>,
    pub pending_camera_focus: Option<Vec2>,
}

impl WorldEditor {
    pub fn new() -> Self {
        let active_rects: Vec<Rect> = Vec::new();
        let mode = WorldEditorMode::Select;
        let inspector = Inspector::new();

        Self {
            mode,
            mode_selector: ModeSelector {
                current: mode,
                options: *ALL_MODES,
            },
            active_rects,
            inspector,
            show_grid: true,
            placing_start: None,
            placing_end: None,
            room_selection: RoomSelection::default(),
            room_marquee: RoomMarquee::default(),
            selection_world_id: None,
            room_drag_start: None,
            pending_camera_focus: None,
        }
    }

    /// Returns `Some(room_id)` only when the user double-clicks a room.
    pub fn update(
        &mut self,
        ctx: &mut WgpuContext,
        camera: &mut Camera2D,
        game: &mut Game,
    ) -> Option<RoomId> {
        let active_world_id = game.current_world_id;
        if self.selection_world_id != active_world_id {
            self.room_selection.clear();
            self.room_drag_start = None;
            self.room_marquee.cancel();
            self.selection_world_id = active_world_id;
        }
        if let Some(world) = game.current_world_mut() {
            world.link_all_room_exits();
            let existing_ids = world.rooms().iter().map(|room| room.id).collect();
            self.room_selection.retain_existing_ids(&existing_ids);
        }

        self.handle_mouse_cursor(ctx);
        self.handle_shortcuts(ctx, camera);
        if should_delete_room_selection(
            Controls::delete(ctx),
            shortcuts_blocked(),
            self.room_selection.primary().is_some(),
        ) {
            self.delete_selected_rooms(game);
        }

        match self.mode {
            WorldEditorMode::Select => self.update_selecting_mode(ctx, camera, game),
            WorldEditorMode::New => {
                self.room_drag_start = None;
                self.room_marquee.cancel();
                self.update_placing_mode(ctx, camera, game)
            }
        }
    }

    fn update_selecting_mode(
        &mut self,
        ctx: &WgpuContext,
        camera: &Camera2D,
        game: &mut Game,
    ) -> Option<RoomId> {
        if ctx.is_mouse_button_pressed(MouseButton::Left) && !self.should_block_canvas(ctx) {
            self.room_marquee.cancel();
            let world_mouse = mouse_world_pos(ctx, camera);
            let world = game.current_world();
            let hit_room = world
                .rooms()
                .iter()
                .find(|room| scaled_room_rect(room, world.grid_size).contains(world_mouse))
                .map(|room| room.id);
            let shift_held = ctx.is_key_down(KeyCode::LeftShift)
                || ctx.is_key_down(KeyCode::RightShift);
            if let Some(room_id) = hit_room {
                if shift_held {
                    self.room_selection.toggle(room_id);
                    self.room_drag_start = None;
                } else {
                    if self.room_selection.contains(room_id) {
                        self.room_selection.set_primary(room_id);
                    } else {
                        self.room_selection.select_only(room_id);
                    }
                    if ctx.is_mouse_button_double_clicked(MouseButton::Left) {
                        self.room_drag_start = None;
                        return Some(room_id);
                    }
                    let ordered_selection = game
                        .current_world()
                        .rooms()
                        .iter()
                        .filter(|room| self.room_selection.contains(room.id))
                        .map(|room| room.id)
                        .collect();
                    self.room_drag_start = Some((world_mouse, ordered_selection));
                }
            } else {
                self.room_drag_start = None;
                let screen_mouse: Vec2 = ctx.mouse_position().into();
                self.room_marquee
                    .begin(world_mouse, screen_mouse, shift_held);
                if !shift_held {
                    self.room_selection.clear();
                }
            }
        }

        if self.room_marquee.is_active() && ctx.is_mouse_button_down(MouseButton::Left) {
            let screen_mouse: Vec2 = ctx.mouse_position().into();
            self.room_marquee
                .update(mouse_world_pos(ctx, camera), screen_mouse);
        }

        if ctx.is_mouse_button_released(MouseButton::Left) {
            if self.room_marquee.is_active() {
                if self.should_block_canvas(ctx) {
                    self.room_marquee.cancel();
                } else {
                    let world_bounds = game
                        .current_world()
                        .rooms()
                        .iter()
                        .map(|room| (room.id, scaled_room_rect(room, game.current_world().grid_size)))
                        .collect::<Vec<_>>();
                    let end_world = mouse_world_pos(ctx, camera);
                    let end_screen: Vec2 = ctx.mouse_position().into();
                    self.room_marquee.finish(
                        &mut self.room_selection,
                        end_world,
                        end_screen,
                        &world_bounds,
                    );
                }
            } else if let Some((start, room_ids)) = self.room_drag_start.take() {
                let delta = mouse_world_pos(ctx, camera) - start;
                if delta != Vec2::ZERO && !self.should_block_canvas(ctx) {
                    self.move_rooms(game, room_ids, delta);
                }
            }
        }
        None
    }

    fn update_placing_mode(
        &mut self,
        ctx: &WgpuContext,
        camera: &Camera2D,
        game: &mut Game,
    ) -> Option<RoomId> {
        if self.should_block_canvas(ctx) {
            return None;
        }

        let grid_size = game.current_world().grid_size;
        let mouse_tile = snap_to_grid(mouse_world_grid(ctx, camera, grid_size));

        if ctx.is_mouse_button_pressed(MouseButton::Left) {
            self.placing_start = Some(mouse_tile);
            self.placing_end = Some(mouse_tile);
        }

        if ctx.is_mouse_button_down(MouseButton::Left) {
            self.placing_end = Some(mouse_tile);
        }

        if ctx.is_mouse_button_released(MouseButton::Left) {
            if let (Some(start), Some(end)) = (self.placing_start, self.placing_end) {
                let (top_left, size) = rect_from_points(start, end);
                let rooms = game.current_world().rooms();
                let should_create =
                    !self.intersects_existing_room(rooms, top_left, size, grid_size);

                if should_create {
                    self.place_room_from_drag(game, top_left, size, grid_size);
                    self.reset_placing();
                    self.reset();
                    return None;
                }
                // Overlap – just abort placement.
                self.reset_placing();
            }
        }
        None
    }

    pub(super) fn intersects_existing_room(
        &self,
        rooms: &[Room],
        top_left: Vec2,
        size: Vec2,
        grid_size: f32,
    ) -> bool {
        let bounds: Vec<(Vec2, Vec2)> = rooms.iter().map(|rm| (rm.position, rm.size)).collect();

        overlaps_existing_rooms(top_left, size, &bounds, grid_size)
    }

    fn delete_selected_rooms(&mut self, game: &mut Game) {
        let room_ids = game
            .current_world()
            .rooms()
            .iter()
            .filter(|room| self.room_selection.contains(room.id))
            .map(|room| room.id)
            .collect::<Vec<_>>();
        if room_ids.is_empty() {
            return;
        }
        let mut game_ctx = game.ctx_mut();
        self.delete_rooms(&mut game_ctx, room_ids);
        self.room_selection.clear();
        self.room_drag_start = None;
    }

    fn reset_placing(&mut self) {
        self.placing_start = None;
        self.placing_end = None;
    }

    pub fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        world_id: WorldId,
        camera: &Camera2D,
        game: &mut Game,
        grid_renderer: &GridRenderer,
    ) {
        ctx.set_camera(camera);
        ctx.clear_background(Color::LIGHTGREY);

        let nav_icons_visible = self.inspector.world.show_navigation_icons();

        let (grid_size, room_map) = {
            let world = game
                .get_world_mut(world_id)
                .expect("World editor requires a world");
            let grid_size = world.grid_size;
            let room_map: HashMap<RoomId, Vec2> = world.rooms()
                .iter()
                .map(|r| (r.id, r.position))
                .collect();
            (grid_size, room_map)
        };

        let nav_icons = collect_nav_icons(&game.ecs, &room_map, grid_size);

        let world = game
            .get_world_mut(world_id)
            .expect("World editor requires a world");

        let rooms = world.rooms();

        grid::draw_grid(ctx, grid_renderer, camera, grid_size);

        self.draw_rooms(ctx, camera, rooms, grid_size);
        self.draw_exits(ctx, rooms, grid_size);

        self.draw_selected_rooms(ctx, rooms, grid_size);
        self.room_marquee
            .draw(ctx, rooms, grid_size, &self.room_selection);
        if !self.should_block_canvas(ctx) {
            match self.mode {
                WorldEditorMode::Select
                    if should_draw_room_hover(
                        self.room_marquee.is_dragging(),
                        self.room_drag_start.is_some(),
                    ) =>
                {
                    self.draw_hovered_room(ctx, camera, rooms, grid_size);
                }
                WorldEditorMode::Select => {}
                WorldEditorMode::New => {
                    self.draw_placing_preview(ctx, camera, rooms, grid_size);
                }
            }
        }

        if nav_icons_visible {
            draw_navigation_icons(ctx, &nav_icons, grid_size);
        }

        self.draw_room_names(ctx, camera, rooms, grid_size);
        self.draw_room_drag_preview(ctx, camera, world, grid_size, &nav_icons);
        draw_world_origin(ctx, camera);
        ctx.set_default_camera();
        self.draw_coordinates(ctx, camera, grid_size);

        self.draw_ui(ctx, camera, game, world_id);
    }

    pub fn init_camera(&mut self, ctx: &WgpuContext, camera: &mut Camera2D, world: &World) {
        let target_room = world.rooms().first();

        if let Some(room) = target_room {
            self.center_on_room(ctx, camera, room, world.grid_size);
        }
    }

    /// Centres the camera on `room` without changing zoom.
    pub fn center_on_room(
        &mut self,
        ctx: &WgpuContext,
        camera: &mut Camera2D,
        room: &Room,
        grid_size: f32,
    ) {
        *camera = EditorCameraController::camera_for_room(ctx, room.size, room.position, grid_size);
    }

    /// Centres the camera on `pos` without changing zoom.
    pub fn center_on_position(&self, camera: &mut Camera2D, pos: Vec2) {
        camera.target = pos;
    }

    fn handle_shortcuts(&mut self, ctx: &WgpuContext, camera: &mut Camera2D) {
        if Controls::g(ctx) {
            self.show_grid = !self.show_grid;
        }
        if should_reset_camera(Controls::r(ctx), shortcuts_blocked()) {
            self.center_on_position(camera, Vec2::ZERO);
        }

        for mode in WorldEditorMode::iter() {
            if let Some(shortcut) = mode.shortcut() {
                if shortcut(ctx) && !shortcuts_blocked() {
                    self.mode = mode;
                    self.mode_selector.current = mode;
                    break;
                }
            }
        }
    }

    #[inline]
    pub(super) fn register_rect(&mut self, rect: Rect) -> Rect {
        self.active_rects.push(rect);
        rect
    }

    fn handle_mouse_cursor(&self, ctx: &mut WgpuContext) {
        if self.should_block_canvas(ctx) {
            ctx.set_cursor_icon(CursorIcon::Default);
        } else {
            match self.mode {
                WorldEditorMode::Select => {
                    ctx.set_cursor_icon(CursorIcon::Pointer);
                }
                WorldEditorMode::New => {
                    ctx.set_cursor_icon(CursorIcon::Crosshair);
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.mode = WorldEditorMode::Select;
        self.mode_selector.current = WorldEditorMode::Select;
        self.placing_start = None;
        self.placing_end = None;
        self.room_drag_start = None;
        self.room_marquee.cancel();
        self.active_rects.clear();
        self.show_grid = true;
    }
}

impl SubEditor for WorldEditor {
    fn active_rects(&self) -> &[Rect] {
        &self.active_rects
    }

    fn should_block_canvas(&self, ctx: &WgpuContext) -> bool {
        let mouse_screen: Vec2 = ctx.mouse_position().into();
        self.active_rects.iter().any(|r| r.contains(mouse_screen))
            || self.inspector.is_mouse_over(ctx)
            || canvas_blocked_by_global_ui(ctx)
    }
}

fn should_reset_camera(r_pressed: bool, shortcuts_are_blocked: bool) -> bool {
    r_pressed && !shortcuts_are_blocked
}

fn should_draw_room_hover(marquee_dragging: bool, room_dragging: bool) -> bool {
    !marquee_dragging && !room_dragging
}

fn should_delete_room_selection(
    backspace_pressed: bool,
    shortcuts_are_blocked: bool,
    has_selection: bool,
) -> bool {
    backspace_pressed && !shortcuts_are_blocked && has_selection
}

/// A slice of all the modes.
static ALL_MODES: Lazy<&'static [WorldEditorMode]> =
    Lazy::new(|| Box::leak(Box::new(WorldEditorMode::iter().collect::<Vec<_>>())));

#[cfg(test)]
mod tests {
    use super::{
        should_delete_room_selection,
        should_draw_room_hover,
        should_reset_camera,
        WorldEditor,
    };
    use bishop::prelude::{Camera2D, Vec2, vec2};

    #[test]
    fn room_delete_shortcut_only_acts_on_unblocked_selected_rooms() {
        assert!(!should_delete_room_selection(false, false, true));
        assert!(!should_delete_room_selection(true, true, true));
        assert!(!should_delete_room_selection(true, false, false));
        assert!(should_delete_room_selection(true, false, true));
    }

    #[test]
    fn origin_camera_reset_shortcut_only_runs_when_unblocked() {
        assert!(!should_reset_camera(false, false));
        assert!(!should_reset_camera(true, true));
        assert!(should_reset_camera(true, false));
    }

    #[test]
    fn room_hover_when_a_room_drag_is_active_is_suppressed() {
        assert!(should_draw_room_hover(false, false));
        assert!(!should_draw_room_hover(true, false));
        assert!(!should_draw_room_hover(false, true));
        assert!(!should_draw_room_hover(true, true));
    }

    #[test]
    fn centering_camera_on_world_origin_preserves_zoom() {
        let editor = WorldEditor::new();
        let mut camera = Camera2D {
            target: vec2(100.0, -40.0),
            zoom: vec2(2.0, 3.0),
            ..Camera2D::default()
        };

        editor.center_on_position(&mut camera, Vec2::ZERO);

        assert_eq!(camera.target, Vec2::ZERO);
        assert_eq!(camera.zoom, vec2(2.0, 3.0));
    }
}
