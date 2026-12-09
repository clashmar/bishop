use crate::room::room_editor::RoomEditor;
use crate::room::selection::{entity_selection_rect, entity_world_rect, selected_tree_roots};
use crate::shared::selection::{box_selection_drag_started, rect_from_two_points, rects_intersect};
use crate::world::coord;
use bishop::prelude::{Camera2D, Draw, MouseButton, Rect, Vec2, WgpuContext};
use engine_core::ecs::Global;
use engine_core::rendering::{outline_thickness, ENTITY_OUTLINE_SCALE};
use engine_core::theme::with_theme;
use bishop::Input;
use engine_core::assets::SpriteManager;
use engine_core::ecs::{Ecs, Entity, Transform};
use engine_core::worlds::{RoomId, RoomLayer};
use std::collections::HashSet;

/// Finishes an active box selection when the left mouse button is released.
pub(crate) fn finish_box_selection(
    editor: &mut RoomEditor,
    ctx: &WgpuContext,
    camera: &Camera2D,
    room_id: RoomId,
    ecs: &Ecs,
    sprite_manager: &mut SpriteManager,
    grid_size: f32,
) -> bool {
    if !editor.drag_state.box_select_active {
        return false;
    }
    if !ctx.is_mouse_button_released(MouseButton::Left) {
        return true;
    }

    let Some(start) = editor.drag_state.box_select_start.take() else {
        editor.drag_state.box_select_active = false;
        return true;
    };
    editor.drag_state.box_select_active = false;

    let start_screen = coord::world_to_screen(ctx, camera, start);
    let mouse_screen: Vec2 = ctx.mouse_position().into();
    if !box_selection_drag_started(start_screen, mouse_screen) {
        return true;
    }

    let box_rect = rect_from_two_points(start, coord::mouse_world_pos(ctx, camera));
    let selected = collect_box_selected_entities(
        ecs,
        room_id,
        editor.active_layer_state.active_layer,
        box_rect,
        sprite_manager,
        grid_size,
    );
    if !selected.is_empty() {
        editor.disable_active_edit_modes();
        let selected_roots = selected_tree_roots(ecs, &selected);
        editor.selected_entities.extend(selected_roots.iter().copied());
        editor.primary_selected_entity = selected_roots.iter().copied().min();
        editor.sync_inspector_to_selection();
    }
    true
}

/// Collects entities intersecting the finished box selection.
pub(crate) fn collect_box_selected_entities(
    ecs: &Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    box_rect: Rect,
    sprite_manager: &mut SpriteManager,
    grid_size: f32,
) -> HashSet<Entity> {
    let mut selected = HashSet::new();
    for &entity in ecs.entities_in_room_layer(room_id, layer) {
        let Some(transform) = ecs.get::<Transform>(entity) else {
            continue;
        };
        let entity_rect = entity_world_rect(
            entity,
            transform.position,
            ecs,
            sprite_manager,
            grid_size,
        );
        if rects_intersect(box_rect, entity_rect) {
            selected.insert(entity);
        }
    }
    selected
}

/// Draws new top-level entity candidates intersecting a live box selection.
pub(crate) fn draw_box_selection_preview(
    ctx: &mut WgpuContext,
    camera: &Camera2D,
    start: Vec2,
    current_selection: &HashSet<Entity>,
    ecs: &Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    sprite_manager: &mut SpriteManager,
    grid_size: f32,
) {
    let start_screen = coord::world_to_screen(ctx, camera, start);
    let mouse_screen: Vec2 = ctx.mouse_position().into();
    if !box_selection_drag_started(start_screen, mouse_screen) {
        return;
    }

    let box_rect = rect_from_two_points(start, coord::mouse_world_pos(ctx, camera));
    let candidates = collect_box_selection_preview_entities(
        ecs,
        room_id,
        layer,
        box_rect,
        current_selection,
        sprite_manager,
        grid_size,
    );
    for entity in candidates {
        if ecs.has::<Global>(entity) {
            continue;
        }
        let Some(transform) = ecs.get::<Transform>(entity) else {
            continue;
        };
        let (draw_pos, size) =
            entity_selection_rect(entity, transform.position, ecs, sprite_manager, grid_size);
        ctx.draw_rectangle_lines(
            draw_pos.x,
            draw_pos.y,
            size.x,
            size.y,
            outline_thickness(grid_size) * ENTITY_OUTLINE_SCALE,
            with_theme(|theme| theme.primary),
        );
    }
}

/// Collects new top-level entity candidates intersecting a live box selection.
pub(crate) fn collect_box_selection_preview_entities(
    ecs: &Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    box_rect: Rect,
    current_selection: &HashSet<Entity>,
    sprite_manager: &mut SpriteManager,
    grid_size: f32,
) -> HashSet<Entity> {
    let intersecting = collect_box_selected_entities(
        ecs,
        room_id,
        layer,
        box_rect,
        sprite_manager,
        grid_size,
    );
    selected_tree_roots(ecs, &intersecting)
        .difference(current_selection)
        .copied()
        .collect()
}
