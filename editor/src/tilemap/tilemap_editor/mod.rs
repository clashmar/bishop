use super::brush_preview::{draw_brush_preview, resolve_brush_source};
mod interactions;
pub use interactions::TilemapTool;
use interactions::{
    can_start_tile_stroke, edit_room_exits, pick_tile_at, should_edit_exit_with_left_press,
    should_show_tile_brush_preview, TileStrokeState, TilemapToolState,
};
use crate::commands::room::*;
use crate::editor_assets::assets::*;
use crate::editor_global::{push_command, push_toast};
use crate::gui::gui_constants::MENU_PANEL_HEIGHT;
use crate::gui::mode_selector::ModeInfo;
use crate::room::drawing::*;
use crate::room::layers::interior_zone_constraints::interior_zones_for_variant;
use crate::shared::input::canvas_blocked_by_global_ui;
use crate::tilemap::resize_handle::*;
use bishop::prelude::*;
use engine_core::assets::SpriteManager;
use engine_core::controls::Controls;
use engine_core::ecs::Ecs;
use engine_core::rendering::{visible_layers_for_state, RoomCompositionContext, RoomRenderState};
use engine_core::theme::with_theme;
use engine_core::tiles::{draw_room_tile_placements, TileDefId, TileMap, TileRegistry};
use engine_core::worlds::*;

fn thickness(grid_size: f32) -> f32 {
    (grid_size * 0.1).max(1.0)
}

#[derive(Clone, Copy, PartialEq)]
pub enum TilemapEditorMode {
    Tiles,
    Exits,
}

/// All tilemap editor sub-modes for the sub-mode selector.
pub static TILEMAP_SUB_MODES: &[TilemapEditorMode] =
    &[TilemapEditorMode::Tiles, TilemapEditorMode::Exits];

impl ModeInfo for TilemapEditorMode {
    fn label(&self) -> &'static str {
        match self {
            TilemapEditorMode::Tiles => "Tiles: T",
            TilemapEditorMode::Exits => "Exits: E",
        }
    }

    fn icon(&self) -> &'static Texture2D {
        match self {
            TilemapEditorMode::Tiles => tile_icon(),
            TilemapEditorMode::Exits => exit_icon(),
        }
    }

    fn shortcut(self) -> Option<fn(&WgpuContext) -> bool> {
        match self {
            TilemapEditorMode::Tiles => Some(Controls::t),
            TilemapEditorMode::Exits => Some(Controls::e),
        }
    }
}

pub(crate) struct TilemapUpdateContext<'a> {
    pub(crate) other_bounds: &'a [(Vec2, Vec2)],
    pub(crate) grid_size: f32,
    pub(crate) tile_registry: &'a TileRegistry,
}

/// Interaction results produced by one tilemap editor update.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TilemapEditorOutput {
    pub(crate) picked_tile_id: Option<TileDefId>,
}

#[derive(Clone, Copy)]
struct TilePlacementContext<'a> {
    room_id: RoomId,
    room_position: Vec2,
    grid_size: f32,
    tile_registry: &'a TileRegistry,
}

struct ReleasedTileStrokePreview {
    room_id: RoomId,
    layer: RoomLayer,
    changes: Vec<TilePlacementChange>,
}

pub struct TileMapEditor {
    pub mode: TilemapEditorMode,
    pub active_layer: RoomLayer,
    resize_handles: Vec<ResizeHandle>,
    active_handle_index: Option<usize>,
    preview_valid: bool,
    selected_tile_def: Option<TileDefId>,
    tool_state: TilemapToolState,
    active_stroke: Option<TileStrokeState>,
    released_stroke_preview: Option<ReleasedTileStrokePreview>,
    external_ui_blocked: bool,
    ui_was_clicked: bool,
    initialized: bool,
    adjacent_exits: Vec<RoomFacingExit>,
    /// Rect of the sub-mode strip for UI blocking.
    pub sub_mode_rect: Option<Rect>,
}

impl TileMapEditor {
    pub fn new() -> Self {
        Self {
            mode: TilemapEditorMode::Tiles,
            active_layer: RoomLayer::Front,
            resize_handles: Vec::new(),
            active_handle_index: None,
            preview_valid: true,
            selected_tile_def: None,
            tool_state: TilemapToolState::default(),
            active_stroke: None,
            released_stroke_preview: None,
            external_ui_blocked: false,
            ui_was_clicked: false,
            initialized: false,
            adjacent_exits: Vec::new(),
            sub_mode_rect: None,
        }
    }

    pub fn set_selected_tile(&mut self, selected_tile_def: Option<TileDefId>) {
        self.selected_tile_def = selected_tile_def;
    }

    pub fn active_tool(&self) -> TilemapTool {
        self.tool_state.active_tool()
    }

    pub fn select_tool(&mut self, tool: TilemapTool) {
        self.tool_state.select(tool, self.mode);
    }

    pub fn set_mode(&mut self, mode: TilemapEditorMode) {
        if self.mode != mode {
            self.active_stroke = None;
        }
        self.mode = mode;
        self.tool_state.set_mode(mode);
    }

    pub fn sync_adjacent_exits(&mut self, adjacent_exits: &[RoomFacingExit]) {
        self.adjacent_exits.clear();
        self.adjacent_exits.extend_from_slice(adjacent_exits);
    }

    pub fn update(
        &mut self,
        ctx: &WgpuContext,
        inspector_blocked: bool,
        camera: &Camera2D,
        room: &mut Room,
        ecs: &Ecs,
        update_ctx: TilemapUpdateContext<'_>,
    ) -> TilemapEditorOutput {
        self.clear_released_stroke_preview();

        if !self.initialized {
            self.ui_was_clicked = true;
            self.initialized = true;
        }

        self.external_ui_blocked = inspector_blocked;

        // Only rebuild handles when not dragging (to preserve drag state)
        if self.active_handle_index.is_none() {
            let idx = room.current_variant_index();
            self.resize_handles =
                ResizeHandle::build_all(&room.variants[idx].tilemap, room.position, update_ctx.grid_size);
        }

        let mouse_screen: Vec2 = ctx.mouse_position().into();
        let screen_w = ctx.screen_width();
        let screen_h = ctx.screen_height();
        let mouse_world = camera.screen_to_world(mouse_screen, screen_w, screen_h);

        let drag_active =
            self.handle_resize_drag(
                ctx,
                mouse_world,
                room,
                update_ctx.other_bounds,
                update_ctx.grid_size,
                room.id,
            );

        self.consume_ui_click(ctx, camera);

        let mut output = TilemapEditorOutput::default();
        if !drag_active && (!self.ui_was_clicked || self.active_stroke.is_some()) {
            let room_position = room.position;
            let idx = room.current_variant_index();
            match self.mode {
                TilemapEditorMode::Tiles => {
                    self.cancel_stroke_if_room_changed(room.id);
                    output.picked_tile_id = self.handle_tile_stroke(
                        ctx,
                        camera,
                        &room.variants[idx].tilemap,
                        ecs,
                        TilePlacementContext {
                            room_id: room.id,
                            room_position,
                            grid_size: update_ctx.grid_size,
                            tile_registry: update_ctx.tile_registry,
                        },
                    );
                },
                TilemapEditorMode::Exits => {
                    self.handle_exit_placement(ctx, camera, room, update_ctx.grid_size)
                },
            }
        }
        output
    }

    pub fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        room: &mut Room,
        assets: (&TileRegistry, &mut SpriteManager),
        ecs: &Ecs,
        grid_size: f32,
    ) {
        let (tile_registry, sprite_manager) = assets;
        let variant_index = room.current_variant_index();
        let variant = &room.variants[variant_index];
        let tilemap = &variant.tilemap;
        let room_position = room.position;
        let room_id = room.id;
        let room_size = room.size;
        let render_state = RoomRenderState {
            current_layer: self.active_layer,
            viewpoint_position: Some(camera.target),
            show_all_back_bounds: true,
        };
        let visible_layers = visible_layers_for_state(&variant.layers, render_state);
        let composition = RoomCompositionContext::resolve(room, render_state, grid_size);

        ctx.clear_background(Color::BLACK);
        ctx.set_camera(camera);
        variant.draw_background(ctx, room_position, room_size, grid_size);
        for layer in visible_layers.ordered_layers {
            let stroke_preview = self.stroke_preview_changes(room_id, layer);
            let excluded_cells = stroke_preview
                .map(|changes| changes.iter().map(|change| change.cell).collect())
                .unwrap_or_default();
            draw_room_tile_placements(
                ctx,
                ecs,
                layer,
                &composition,
                tile_registry,
                sprite_manager,
                &excluded_cells,
            );
            if let Some(changes) = stroke_preview {
                Self::draw_stroke_preview(
                    ctx,
                    sprite_manager,
                    tile_registry,
                    changes,
                    room_position,
                    grid_size,
                );
            }
        }
        if should_show_tile_brush_preview(self.mode, self.active_tool())
            && self.active_stroke.is_none()
            && self.released_stroke_preview.is_none()
            && !self.is_mouse_over_ui(ctx, camera)
        {
            if let Some(tile_id) = self.selected_tile_def {
                if let Some((sprite_id, source)) = resolve_brush_source(tile_registry, tile_id) {
                    if let Some((x, y)) = self
                        .get_hovered_tile(ctx, camera, tilemap, room_position, grid_size)
                        .and_then(|pos| pos.as_usize())
                    {
                        let tile_pos = Vec2::new(x as f32 * grid_size, y as f32 * grid_size)
                            + room_position;
                        draw_brush_preview(
                            ctx,
                            sprite_manager,
                            sprite_id,
                            source,
                            Rect::new(tile_pos.x, tile_pos.y, grid_size, grid_size),
                            0.55,
                        );
                    }
                }
            }
        }
        draw_exit_placeholders(ctx, &room.exits, room_position, self.active_layer, grid_size);
        self.draw_adjacent_exits(ctx, grid_size);
        self.draw_hover_highlight(ctx, camera, tilemap, room_position, grid_size);

        if self.active_handle_index.is_some() {
            draw_all_camera_viewports(ctx, camera, ecs, room_id, self.active_layer);
        }

        self.draw_resize_handles(
            ctx,
            camera,
            Rect::new(room_position.x, room_position.y, room_size.x, room_size.y),
            grid_size,
        );
    }

    pub fn reset(&mut self) {
        self.mode = TilemapEditorMode::Tiles;
        self.active_layer = RoomLayer::Front;
        self.tool_state = TilemapToolState::default();
        self.initialized = false;
        self.selected_tile_def = None;
        self.active_stroke = None;
        self.released_stroke_preview = None;
        self.external_ui_blocked = false;
        self.ui_was_clicked = false;
        self.active_handle_index = None;
        self.resize_handles.clear();
        self.adjacent_exits.clear();
        self.sub_mode_rect = None;
    }

    fn stroke_preview_changes(
        &self,
        room_id: RoomId,
        layer: RoomLayer,
    ) -> Option<&[TilePlacementChange]> {
        self.active_stroke
            .as_ref()
            .filter(|stroke| stroke.room_id() == room_id && stroke.layer() == layer)
            .map(TileStrokeState::preview_changes)
            .or_else(|| {
                self.released_stroke_preview
                    .as_ref()
                    .filter(|preview| {
                        self.mode == TilemapEditorMode::Tiles
                            && preview.room_id == room_id
                            && preview.layer == layer
                    })
                    .map(|preview| preview.changes.as_slice())
            })
    }

    fn draw_stroke_preview(
        ctx: &mut WgpuContext,
        sprite_manager: &mut SpriteManager,
        tile_registry: &TileRegistry,
        changes: &[TilePlacementChange],
        room_position: Vec2,
        grid_size: f32,
    ) {
        for change in changes {
            let Some(placement) = change.after else {
                continue;
            };
            let Some((sprite_id, source)) =
                resolve_brush_source(tile_registry, placement.definition)
            else {
                continue;
            };
            let tile_position =
                Vec2::new(placement.grid_x as f32 * grid_size, placement.grid_y as f32 * grid_size)
                    + room_position;
            draw_brush_preview(
                ctx,
                sprite_manager,
                sprite_id,
                source,
                Rect::new(tile_position.x, tile_position.y, grid_size, grid_size),
                1.0,
            );
        }
    }

    /// Handle resize handle drag operations.
    /// Returns true if a drag is active (to block tile placement).
    fn handle_resize_drag(
        &mut self,
        ctx: &WgpuContext,
        mouse_world: Vec2,
        room: &Room,
        other_bounds: &[(Vec2, Vec2)],
        grid_size: f32,
        room_id: RoomId,
    ) -> bool {
        let idx = room.current_variant_index();
        let map = &room.variants[idx].tilemap;

        // Check for drag start
        if ctx.is_mouse_button_pressed(MouseButton::Left) && self.active_handle_index.is_none() {
            for (i, handle) in self.resize_handles.iter_mut().enumerate() {
                if handle.is_hovered(mouse_world) {
                    handle.begin_drag(mouse_world);
                    self.active_handle_index = Some(i);
                    self.ui_was_clicked = true;
                    break;
                }
            }
        }

        // Update active drag
        if let Some(handle_idx) = self.active_handle_index {
            // Cancel drag on any key press
            if Controls::any_key_pressed(ctx) {
                self.resize_handles[handle_idx].end_drag();
                self.active_handle_index = None;
                return false;
            }

            let handle = &mut self.resize_handles[handle_idx];
            let delta = handle.update_drag(mouse_world, grid_size);

            let preview_data = handle.compute_preview_bounds(room.position, room.size, grid_size);

            let interior_zones = interior_zones_for_variant(room, idx);
            let resize_result = validate_resize(
                map,
                &room.exits,
                ResizeValidationParams {
                    side: handle.side,
                    delta,
                    grid_size,
                },
                other_bounds,
                preview_data,
                interior_zones,
            );

            self.preview_valid = matches!(resize_result, ResizeResult::Success);

            // Check for drag end
            if ctx.is_mouse_button_released(MouseButton::Left) {
                let should_apply = self.preview_valid && delta != 0;

                if should_apply {
                    let cmd = ResizeTilemapCmd::new(room_id, idx, handle.side, delta);
                    push_command(Box::new(cmd));
                }

                handle.end_drag();
                self.active_handle_index = None;

                if !should_apply {
                    if let Some(msg) = resize_result_message(resize_result) {
                        push_toast(msg, 2.5);
                    }
                }
            }

            return true;
        }

        false
    }

    fn consume_ui_click(&mut self, ctx: &WgpuContext, camera: &Camera2D) {
        if (ctx.is_mouse_button_pressed(MouseButton::Left)
            || ctx.is_mouse_button_pressed(MouseButton::Right))
            && self.is_mouse_over_ui(ctx, camera)
        {
            self.ui_was_clicked = true;
            return;
        }

        if ctx.is_mouse_button_released(MouseButton::Left)
            || !ctx.is_mouse_button_down(MouseButton::Left) && self.active_handle_index.is_none()
        {
            self.ui_was_clicked = false;
        }
    }

    fn handle_tile_stroke(
        &mut self,
        ctx: &WgpuContext,
        camera: &Camera2D,
        map: &TileMap,
        ecs: &Ecs,
        room_ctx: TilePlacementContext,
    ) -> Option<TileDefId> {
        let mouse_over_ui = self.is_mouse_over_ui(ctx, camera);
        let hovered_cell = if mouse_over_ui {
            None
        } else {
            self.get_hovered_tile(
                ctx,
                camera,
                map,
                room_ctx.room_position,
                room_ctx.grid_size,
            )
            .and_then(|position| position.as_usize())
        };
        let left_pressed = ctx.is_mouse_button_pressed(MouseButton::Left);
        let left_down = ctx.is_mouse_button_down(MouseButton::Left);
        let left_released = ctx.is_mouse_button_released(MouseButton::Left);
        let tool = self.active_tool();

        if self.active_stroke.is_none() && tool == TilemapTool::Pick {
            if !can_start_tile_stroke(left_pressed, self.ui_was_clicked, mouse_over_ui) {
                return None;
            }
            let cell = hovered_cell?;
            return pick_tile_at(
                &mut self.tool_state,
                ecs,
                room_ctx.room_id,
                self.active_layer,
                cell,
            );
        }

        if self.active_stroke.is_none()
            && can_start_tile_stroke(left_pressed, self.ui_was_clicked, mouse_over_ui)
            && hovered_cell.is_some()
        {
            let brush = match tool {
                TilemapTool::Paint => self.selected_tile_def.filter(|definition| {
                    resolve_brush_source(room_ctx.tile_registry, *definition).is_some()
                }),
                TilemapTool::Erase | TilemapTool::Pick => None,
            };
            self.active_stroke = TileStrokeState::new(
                room_ctx.room_id,
                self.active_layer,
                tool,
                brush,
            );
        }

        if let Some(stroke) = self.active_stroke.as_mut() {
            if left_pressed || left_down || left_released {
                if let Some(cell) = hovered_cell {
                    let room_id = stroke.room_id();
                    let layer = stroke.layer();
                    stroke.sample(cell, |(x, y)| {
                        ecs.tile_placement_at(room_id, layer, x, y)
                    });
                } else {
                    stroke.break_path();
                }
            }
        }

        if left_released {
            self.finish_tile_stroke();
        }
        None
    }

    fn finish_tile_stroke(&mut self) {
        let Some(stroke) = self.active_stroke.take() else {
            return;
        };
        let (room_id, layer, changes) = stroke.finish();
        if !changes.is_empty() {
            self.released_stroke_preview = Some(ReleasedTileStrokePreview {
                room_id,
                layer,
                changes: changes.clone(),
            });
            push_command(Box::new(SetTilePlacementsCmd::new(room_id, layer, changes)));
        }
    }

    fn clear_released_stroke_preview(&mut self) {
        self.released_stroke_preview = None;
    }

    fn cancel_stroke_if_room_changed(&mut self, room_id: RoomId) {
        if self
            .active_stroke
            .as_ref()
            .is_some_and(|stroke| stroke.room_id() != room_id)
        {
            self.active_stroke = None;
        }
    }

    fn handle_exit_placement(
        &mut self,
        ctx: &WgpuContext,
        camera: &Camera2D,
        room: &Room,
        grid_size: f32,
    ) {
        if self.is_mouse_over_ui(ctx, camera) {
            return;
        }

        let tool = self.active_tool();
        if !should_edit_exit_with_left_press(
            tool,
            ctx.is_mouse_button_pressed(MouseButton::Left),
        ) {
            return;
        }

        let variant_index = room.current_variant_index();
        let map = &room.variants[variant_index].tilemap;
        if let Some(tile_pos) = self.get_hovered_edge(ctx, camera, map, room.position, grid_size) {
            let target_exit = Exit {
                position: vec2(tile_pos.x() as f32, tile_pos.y() as f32),
                direction: self.exit_direction_from_position(tile_pos, map),
                layer: self.active_layer,
                target_room_id: None,
            };
            if let Some(after) = edit_room_exits(&room.exits, target_exit, tool) {
                push_command(Box::new(SetRoomExitsCmd::new(room.id, after)));
            }
        }
    }

    /// Draws exits from adjacent rooms that face toward this room (only in Exits mode).
    fn draw_adjacent_exits(&self, ctx: &mut WgpuContext, grid_size: f32) {
        if !matches!(self.mode, TilemapEditorMode::Exits) {
            return;
        }

        for exit in self
            .adjacent_exits
            .iter()
            .filter(|exit| exit.layer == self.active_layer)
        {
            let world_pixel_pos = exit.world_grid_position * grid_size;
            draw_adjacent_exit_arrow(
                ctx,
                world_pixel_pos,
                exit.direction,
                exit.layer,
                self.active_layer,
                grid_size,
            );
        }
    }

    fn draw_hover_highlight(
        &self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        map: &TileMap,
        room_position: Vec2,
        grid_size: f32,
    ) {
        if self.is_mouse_over_ui(ctx, camera) {
            return;
        }

        let tile_pos = match self.mode {
            TilemapEditorMode::Tiles => {
                self.get_hovered_tile(ctx, camera, map, room_position, grid_size)
            }
            TilemapEditorMode::Exits => {
                self.get_hovered_edge(ctx, camera, map, room_position, grid_size)
            }
        };

        if let Some(tile_pos) = tile_pos {
            let line_width = thickness(grid_size);

            let x = tile_pos.x() as f32 * grid_size + room_position.x;
            let y = tile_pos.y() as f32 * grid_size + room_position.y;

            match self.mode {
                TilemapEditorMode::Tiles => {
                    ctx.draw_rectangle_lines(
                        x,
                        y,
                        grid_size,
                        grid_size,
                        line_width,
                        with_theme(|theme| theme.highlight),
                    );
                }
                TilemapEditorMode::Exits => {
                    let exit_direction = self.exit_direction_from_position(tile_pos, map);
                    draw_exit_arrow(
                        ctx,
                        vec2(x, y),
                        exit_direction,
                        self.active_layer,
                        self.active_layer,
                        grid_size,
                    );
                }
            }
        }
    }

    fn draw_resize_handles(
        &mut self,
        ctx: &mut WgpuContext,
        camera: &Camera2D,
        room_rect: Rect,
        grid_size: f32,
    ) {
        for (i, handle) in self.resize_handles.iter().enumerate() {
            let is_active = self.active_handle_index == Some(i);
            handle.draw(ctx, camera, is_active, self.preview_valid, grid_size);

            if is_active {
                handle.draw_preview(
                    ctx,
                    room_rect.top_left(),
                    vec2(room_rect.w, room_rect.h),
                    grid_size,
                    self.preview_valid,
                );
            }
        }
    }

    fn get_hovered_tile(
        &self,
        ctx: &WgpuContext,
        camera: &Camera2D,
        map: &TileMap,
        room_position: Vec2,
        grid_size: f32,
    ) -> Option<GridPos> {
        let mouse_pos: Vec2 = ctx.mouse_position().into();
        let world_pos = camera.screen_to_world(mouse_pos, ctx.screen_width(), ctx.screen_height());
        let local_pos = world_pos - room_position;
        let pos = GridPos::from_world(local_pos, grid_size);

        if pos.is_in_bounds(map.width, map.height) {
            Some(pos)
        } else {
            None
        }
    }

    fn get_hovered_edge(
        &self,
        ctx: &WgpuContext,
        camera: &Camera2D,
        map: &TileMap,
        room_position: Vec2,
        grid_size: f32,
    ) -> Option<GridPos> {
        let mouse_pos: Vec2 = ctx.mouse_position().into();
        let world_pos = camera.screen_to_world(mouse_pos, ctx.screen_width(), ctx.screen_height());
        let local_pos = world_pos - room_position;
        let edge_pos = GridPos::from_world_edge(local_pos, map, grid_size);

        let x_outside = edge_pos.x() < 0 || edge_pos.x() >= map.width as i32;
        let y_outside = edge_pos.y() < 0 || edge_pos.y() >= map.height as i32;

        // Only allow positions strictly outside one axis (no corners)
        if x_outside ^ y_outside {
            Some(edge_pos)
        } else {
            None
        }
    }

    fn is_mouse_over_ui(&self, ctx: &WgpuContext, camera: &Camera2D) -> bool {
        let mouse_screen: Vec2 = ctx.mouse_position().into();
        let mouse_world =
            camera.screen_to_world(mouse_screen, ctx.screen_width(), ctx.screen_height());

        // Check menu bar area
        let over_menu_bar = mouse_screen.y < MENU_PANEL_HEIGHT;

        // Check sub-mode strip
        let over_sub_mode = self.sub_mode_rect.is_some_and(|r| r.contains(mouse_screen));

        over_menu_bar
            || over_sub_mode
            || self.external_ui_blocked
            || self
                .resize_handles
                .iter()
                .any(|h| h.is_hovered(mouse_world))
            || self.active_handle_index.is_some()
            || canvas_blocked_by_global_ui(ctx)
    }

    fn exit_direction_from_position(&self, tile_pos: GridPos, map: &TileMap) -> ExitDirection {
        match tile_pos {
            GridPos(p) if p.y == -1 => ExitDirection::Up,
            GridPos(p) if p.y == map.height as i32 => ExitDirection::Down,
            GridPos(p) if p.x == -1 => ExitDirection::Left,
            GridPos(p) if p.x == map.width as i32 => ExitDirection::Right,
            GridPos(p) if p.y == 0 => ExitDirection::Up,
            GridPos(p) if p.y as usize == map.height - 1 => ExitDirection::Down,
            GridPos(p) if p.x == 0 => ExitDirection::Left,
            GridPos(p) if p.x as usize == map.width - 1 => ExitDirection::Right,
            _ => unreachable!("Hovered edge positions should always map to one exit direction"),
        }
    }

}

fn resize_result_message(result: ResizeResult) -> Option<&'static str> {
    match result {
        ResizeResult::InvalidDimensions => Some("Invalid resize dimensions"),
        ResizeResult::Overlap => Some("Resize can not overlap rooms"),
        ResizeResult::StrandedExit => Some("Resize can not strand exits"),
        ResizeResult::InteriorZonesOutOfBounds => Some("Cannot leave interior zones out of bounds"),
        ResizeResult::Success => None,
    }
}

#[cfg(test)]
mod tests;
