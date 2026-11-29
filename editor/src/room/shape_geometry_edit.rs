use bishop::prelude::{Rect, Vec2, vec2};
use engine_core::ecs::{Pivot, Shape2D, Transform};
use engine_core::rendering::pivot_adjusted_position;

use crate::room::bounds_edit::{
    BoundsEditConfig, Handle, HandleAction, compute_circle_handles, compute_rect_handles,
    snap_rect_delta,
};
use crate::world::coord::round_to_grid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShapeGeometry {
    pub shape: Shape2D,
    pub offset: Vec2,
}

pub(crate) fn compute_handles(
    transform_position: Vec2,
    pivot: Pivot,
    geometry: ShapeGeometry,
    grid_size: f32,
) -> Vec<Handle> {
    let (width, height) = geometry.shape.size();
    let size = vec2(width, height);
    let top_left = pivot_adjusted_position(transform_position + geometry.offset, size, pivot);

    match geometry.shape {
        Shape2D::Aabb { .. } => {
            compute_rect_handles(Rect::new(top_left.x, top_left.y, width, height), grid_size)
        }
        Shape2D::Circle { radius } => {
            let center = vec2(top_left.x + radius, top_left.y + radius);
            compute_circle_handles(center, radius, grid_size)
        }
        Shape2D::Capsule { radius, height } => {
            let handle_size = grid_size * 0.1;
            let top_center_y = top_left.y + radius;
            let bottom_center_y = top_left.y + radius + height;
            let center_x = top_left.x + width * 0.5;
            let center_y = (top_center_y + bottom_center_y) * 0.5;
            vec![
                Handle {
                    rect: Rect::new(
                        top_left.x - handle_size,
                        center_y - handle_size,
                        handle_size * 2.0,
                        handle_size * 2.0,
                    ),
                    action: HandleAction::ResizeCapsuleRadiusLeft,
                },
                Handle {
                    rect: Rect::new(
                        top_left.x + width - handle_size,
                        center_y - handle_size,
                        handle_size * 2.0,
                        handle_size * 2.0,
                    ),
                    action: HandleAction::ResizeCapsuleRadiusRight,
                },
                Handle {
                    rect: Rect::new(
                        center_x - handle_size,
                        top_left.y - handle_size,
                        handle_size * 2.0,
                        handle_size * 2.0,
                    ),
                    action: HandleAction::ResizeCapsuleHeightTop,
                },
                Handle {
                    rect: Rect::new(
                        center_x - handle_size,
                        top_left.y + height + radius * 2.0 - handle_size,
                        handle_size * 2.0,
                        handle_size * 2.0,
                    ),
                    action: HandleAction::ResizeCapsuleHeightBottom,
                },
                Handle {
                    rect: Rect::new(
                        center_x - handle_size,
                        center_y - handle_size,
                        handle_size * 2.0,
                        handle_size * 2.0,
                    ),
                    action: HandleAction::MoveOffset,
                },
            ]
        }
        Shape2D::Point => {
            let handle_size = grid_size * 0.1;
            vec![Handle {
                rect: Rect::new(
                    transform_position.x + geometry.offset.x - handle_size,
                    transform_position.y + geometry.offset.y - handle_size,
                    handle_size * 2.0,
                    handle_size * 2.0,
                ),
                action: HandleAction::MoveOffset,
            }]
        }
    }
}

pub(crate) fn apply_shape_handle_drag(
    mut geometry: ShapeGeometry,
    transform: Transform,
    action: HandleAction,
    drag_start: Vec2,
    mouse_world: Vec2,
    config: BoundsEditConfig,
) -> ShapeGeometry {
    let delta = mouse_world - drag_start;
    let snap_step = config.snap_step();

    match action {
        HandleAction::MoveOffset => {
            let target_offset = geometry.offset + delta;
            if config.snap_enabled {
                let world_x = transform.position.x + target_offset.x;
                let world_y = transform.position.y + target_offset.y;
                geometry.offset.x = round_to_grid(world_x, snap_step) - transform.position.x;
                geometry.offset.y = round_to_grid(world_y, snap_step) - transform.position.y;
            } else {
                geometry.offset = target_offset;
            }
        }
        HandleAction::ResizeAabbTopLeft
        | HandleAction::ResizeAabbTopRight
        | HandleAction::ResizeAabbBottomLeft
        | HandleAction::ResizeAabbBottomRight
        | HandleAction::ResizeTop
        | HandleAction::ResizeBottom
        | HandleAction::ResizeLeft
        | HandleAction::ResizeRight => {
            let snapped_delta = if config.snap_enabled {
                snap_aabb_delta(geometry, &transform, action, delta, snap_step)
            } else {
                delta
            };
            let resized = if config.shift_held {
                resized_aabb_uniform(geometry, transform, action, snapped_delta)
            } else {
                resized_aabb(geometry, transform, action, snapped_delta)
            };
            if let Some(resized) = resized {
                geometry = resized;
            }
        }
        HandleAction::ResizeCircleRadius => {
            let snapped_mouse = if config.snap_enabled {
                vec2(
                    round_to_grid(mouse_world.x, snap_step),
                    round_to_grid(mouse_world.y, snap_step),
                )
            } else {
                mouse_world
            };
            if let Some(resized) = resized_circle(geometry, transform, drag_start, snapped_mouse) {
                geometry = resized;
            }
        }
        HandleAction::ResizeCapsuleRadiusLeft
        | HandleAction::ResizeCapsuleRadiusRight
        | HandleAction::ResizeCapsuleHeightTop
        | HandleAction::ResizeCapsuleHeightBottom => {
            let snapped_delta = if config.snap_enabled {
                snap_capsule_delta(geometry, &transform, action, delta, snap_step)
            } else {
                delta
            };
            if let Some(resized) = resized_capsule(geometry, transform, action, snapped_delta) {
                geometry = resized;
            }
        }
    }

    geometry
}

pub(crate) fn resized_aabb(
    initial: ShapeGeometry,
    transform: Transform,
    action: HandleAction,
    delta: Vec2,
) -> Option<ShapeGeometry> {
    let Shape2D::Aabb { width, height } = initial.shape else {
        return None;
    };

    let top_left = top_left(initial, transform);
    let min_size = 1.0;
    let left = top_left.x;
    let top = top_left.y;
    let right = left + width;
    let bottom = top + height;

    let (new_left, new_top, new_right, new_bottom) = match action {
        HandleAction::ResizeAabbTopLeft => (
            (left + delta.x).min(right - min_size),
            (top + delta.y).min(bottom - min_size),
            right,
            bottom,
        ),
        HandleAction::ResizeAabbTopRight => (
            left,
            (top + delta.y).min(bottom - min_size),
            (right + delta.x).max(left + min_size),
            bottom,
        ),
        HandleAction::ResizeAabbBottomLeft => (
            (left + delta.x).min(right - min_size),
            top,
            right,
            (bottom + delta.y).max(top + min_size),
        ),
        HandleAction::ResizeAabbBottomRight => (
            left,
            top,
            (right + delta.x).max(left + min_size),
            (bottom + delta.y).max(top + min_size),
        ),
        HandleAction::ResizeTop => (left, (top + delta.y).min(bottom - min_size), right, bottom),
        HandleAction::ResizeBottom => (left, top, right, (bottom + delta.y).max(top + min_size)),
        HandleAction::ResizeLeft => ((left + delta.x).min(right - min_size), top, right, bottom),
        HandleAction::ResizeRight => (left, top, (right + delta.x).max(left + min_size), bottom),
        _ => return None,
    };

    Some(geometry_with_bounds(
        new_left,
        new_top,
        new_right - new_left,
        new_bottom - new_top,
        transform,
        Shape2D::Aabb {
            width: new_right - new_left,
            height: new_bottom - new_top,
        },
    ))
}

pub(crate) fn resized_aabb_uniform(
    initial: ShapeGeometry,
    transform: Transform,
    action: HandleAction,
    delta: Vec2,
) -> Option<ShapeGeometry> {
    let Shape2D::Aabb { width, height } = initial.shape else {
        return None;
    };

    let size = vec2(width, height);
    let initial_top_left = top_left(initial, transform);
    let center = initial_top_left + size * 0.5;
    let delta_magnitude = match action {
        HandleAction::ResizeAabbTopLeft => (-delta.x).max(-delta.y),
        HandleAction::ResizeAabbTopRight => delta.x.max(-delta.y),
        HandleAction::ResizeAabbBottomLeft => (-delta.x).max(delta.y),
        HandleAction::ResizeAabbBottomRight => delta.x.max(delta.y),
        HandleAction::ResizeTop => -delta.y,
        HandleAction::ResizeBottom => delta.y,
        HandleAction::ResizeLeft => -delta.x,
        HandleAction::ResizeRight => delta.x,
        _ => return None,
    };

    let new_half = (size.x.max(size.y) * 0.5 + delta_magnitude).max(0.5);
    let new_size = new_half * 2.0;
    let new_top_left = center - Vec2::splat(new_half);
    Some(geometry_with_bounds(
        new_top_left.x,
        new_top_left.y,
        new_size,
        new_size,
        transform,
        Shape2D::Aabb {
            width: new_size,
            height: new_size,
        },
    ))
}

pub(crate) fn resized_circle(
    initial: ShapeGeometry,
    transform: Transform,
    drag_start: Vec2,
    mouse_world: Vec2,
) -> Option<ShapeGeometry> {
    let Shape2D::Circle { radius } = initial.shape else {
        return None;
    };

    let initial_top_left = top_left(initial, transform);
    let center = initial_top_left + Vec2::splat(radius);
    let start_len = (drag_start - center).length();
    let new_len = (mouse_world - center).length();
    let new_radius = (radius + (new_len - start_len)).max(0.5);
    let new_size = Vec2::splat(new_radius * 2.0);
    let new_top_left = center - new_size * 0.5;
    Some(geometry_with_bounds(
        new_top_left.x,
        new_top_left.y,
        new_size.x,
        new_size.y,
        transform,
        Shape2D::Circle { radius: new_radius },
    ))
}

pub(crate) fn resized_capsule(
    initial: ShapeGeometry,
    transform: Transform,
    action: HandleAction,
    delta: Vec2,
) -> Option<ShapeGeometry> {
    let Shape2D::Capsule { radius, height } = initial.shape else {
        return None;
    };

    let width = radius * 2.0;
    let total_height = height + width;
    let initial_top_left = top_left(initial, transform);
    let left = initial_top_left.x;
    let top = initial_top_left.y;
    let right = left + width;
    let bottom = top + total_height;
    let min_width = 1.0;
    let min_straight_height = 0.001;
    let max_width = (total_height - min_straight_height).max(min_width);
    let min_total_height = width + min_straight_height;

    let (new_left, new_top, new_width, new_total_height) = match action {
        HandleAction::ResizeCapsuleRadiusLeft => {
            let min_left = right - max_width;
            let clamped_left = (left + delta.x).min(right - min_width).max(min_left);
            (clamped_left, top, right - clamped_left, total_height)
        }
        HandleAction::ResizeCapsuleRadiusRight => {
            let max_right = left + max_width;
            let clamped_right = (right + delta.x).max(left + min_width).min(max_right);
            (left, top, clamped_right - left, total_height)
        }
        HandleAction::ResizeCapsuleHeightTop => {
            let clamped_top = (top + delta.y).min(bottom - min_total_height);
            (left, clamped_top, width, bottom - clamped_top)
        }
        HandleAction::ResizeCapsuleHeightBottom => {
            let clamped_bottom = (bottom + delta.y).max(top + min_total_height);
            (left, top, width, clamped_bottom - top)
        }
        _ => return None,
    };

    let new_radius = new_width * 0.5;
    let new_height = new_total_height - new_width;
    Some(geometry_with_bounds(
        new_left,
        new_top,
        new_width,
        new_total_height,
        transform,
        Shape2D::Capsule {
            radius: new_radius,
            height: new_height,
        },
    ))
}

fn geometry_with_bounds(
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    transform: Transform,
    shape: Shape2D,
) -> ShapeGeometry {
    let pivot = transform.pivot.as_normalized();
    ShapeGeometry {
        shape,
        offset: vec2(left, top) - transform.position + vec2(width * pivot.x, height * pivot.y),
    }
}

fn top_left(geometry: ShapeGeometry, transform: Transform) -> Vec2 {
    let (width, height) = geometry.shape.size();
    pivot_adjusted_position(
        transform.position + geometry.offset,
        vec2(width, height),
        transform.pivot,
    )
}

fn snap_aabb_delta(
    initial: ShapeGeometry,
    transform: &Transform,
    action: HandleAction,
    delta: Vec2,
    snap_step: f32,
) -> Vec2 {
    let top_left = top_left(initial, *transform);
    snap_rect_delta(
        Rect::new(
            top_left.x,
            top_left.y,
            initial.shape.size().0,
            initial.shape.size().1,
        ),
        action,
        delta,
        snap_step,
    )
}

fn snap_capsule_delta(
    initial: ShapeGeometry,
    transform: &Transform,
    action: HandleAction,
    delta: Vec2,
    snap_step: f32,
) -> Vec2 {
    let Shape2D::Capsule { radius, height } = initial.shape else {
        return delta;
    };
    let top_left = top_left(initial, *transform);
    let left = top_left.x;
    let top = top_left.y;
    let right = left + radius * 2.0;
    let bottom = top + height + radius * 2.0;

    match action {
        HandleAction::ResizeCapsuleRadiusLeft => {
            vec2(round_to_grid(left + delta.x, snap_step) - left, delta.y)
        }
        HandleAction::ResizeCapsuleRadiusRight => {
            vec2(round_to_grid(right + delta.x, snap_step) - right, delta.y)
        }
        HandleAction::ResizeCapsuleHeightTop => {
            vec2(delta.x, round_to_grid(top + delta.y, snap_step) - top)
        }
        HandleAction::ResizeCapsuleHeightBottom => {
            vec2(delta.x, round_to_grid(bottom + delta.y, snap_step) - bottom)
        }
        _ => delta,
    }
}

#[cfg(test)]
#[path = "tests/shape_geometry_edit_tests.rs"]
mod tests;
