use crate::room::shape_geometry_edit::{ShapeGeometry, apply_shape_handle_drag};
use crate::room::bounds_edit::{BoundsEditConfig, HandleAction};
use bishop::prelude::{Vec2, vec2};
use engine_core::ecs::{Pivot, Shape2D, Transform};

#[test]
fn shift_resize_makes_aabb_square_while_preserving_its_center() {
    let initial = ShapeGeometry {
        shape: Shape2D::Aabb {
            width: 16.0,
            height: 8.0,
        },
        offset: Vec2::ZERO,
    };
    let transform = Transform {
        pivot: Pivot::TopLeft,
        ..Default::default()
    };

    let resized = apply_shape_handle_drag(
        initial,
        transform,
        HandleAction::ResizeAabbBottomRight,
        Vec2::ZERO,
        vec2(4.0, 6.0),
        BoundsEditConfig {
            grid_size: 16.0,
            snap_enabled: false,
            shift_held: true,
        },
    );

    assert_eq!(resized.shape, Shape2D::Aabb { width: 28.0, height: 28.0 });
    assert_eq!(resized.offset, vec2(-6.0, -10.0));
}

#[test]
fn snap_moves_geometry_offset_to_half_grid_steps() {
    let initial = ShapeGeometry {
        shape: Shape2D::Aabb {
            width: 16.0,
            height: 16.0,
        },
        offset: Vec2::ZERO,
    };
    let transform = Transform::default();

    let moved = apply_shape_handle_drag(
        initial,
        transform,
        HandleAction::MoveOffset,
        Vec2::ZERO,
        vec2(5.0, -5.0),
        BoundsEditConfig {
            grid_size: 16.0,
            snap_enabled: true,
            shift_held: false,
        },
    );

    assert_eq!(moved.offset, vec2(8.0, -8.0));
}

#[test]
fn capsule_height_handle_cannot_collapse_the_straight_section_to_zero() {
    let initial = ShapeGeometry {
        shape: Shape2D::Capsule {
            radius: 4.0,
            height: 5.0,
        },
        offset: Vec2::ZERO,
    };
    let transform = Transform {
        pivot: Pivot::TopLeft,
        ..Default::default()
    };

    let resized = apply_shape_handle_drag(
        initial,
        transform,
        HandleAction::ResizeCapsuleHeightTop,
        Vec2::ZERO,
        vec2(0.0, 100.0),
        BoundsEditConfig {
            grid_size: 16.0,
            snap_enabled: false,
            shift_held: false,
        },
    );

    let Shape2D::Capsule { height, .. } = resized.shape else {
        panic!("capsule resize should preserve its primitive");
    };
    assert!(height > 0.0);
}

#[test]
fn aabb_bottom_right_handle_resize_keeps_top_left_anchored() {
    let initial = ShapeGeometry {
        shape: Shape2D::Aabb {
            width: 16.0,
            height: 16.0,
        },
        offset: Vec2::ZERO,
    };
    let transform = Transform {
        pivot: Pivot::TopLeft,
        ..Default::default()
    };

    let resized = apply_shape_handle_drag(
        initial,
        transform,
        HandleAction::ResizeAabbBottomRight,
        Vec2::ZERO,
        vec2(8.0, 4.0),
        BoundsEditConfig {
            grid_size: 16.0,
            snap_enabled: false,
            shift_held: false,
        },
    );

    assert_eq!(
        resized,
        ShapeGeometry {
            shape: Shape2D::Aabb {
                width: 24.0,
                height: 20.0,
            },
            offset: Vec2::ZERO,
        },
    );
}
