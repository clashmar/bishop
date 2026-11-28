use super::{
    OccluderHandleDragState,
    apply_occluder_handle_drag,
    selected_occluder_edit_nudge,
    selected_occluder_handle_hit,
};
use crate::room::bounds_edit::{BoundsEditConfig, HandleAction};
use bishop::prelude::{Vec2, vec2};
use engine_core::ecs::{Ecs, Occluder, OccluderSource, Pivot, Shape2D, Transform};
use engine_core::worlds::{RoomId, RoomLayer};

#[test]
fn selected_occluder_handle_hit_returns_the_aabb_resize_action() {
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            position: Vec2::ZERO,
            pivot: Pivot::TopLeft,
            ..Default::default()
        })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 16.0,
                    height: 16.0,
                },
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .finish();

    let hit = selected_occluder_handle_hit(Some(entity), &ecs, vec2(16.0, 16.0), 16.0);

    assert!(matches!(
        hit,
        Some((hit_entity, HandleAction::ResizeAabbBottomRight, _)) if hit_entity == entity
    ));
}

#[test]
fn selected_occluder_edit_nudge_returns_offset_update_for_room_entity() {
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform::default())
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 16.0,
                    height: 16.0,
                },
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .with_current_room(RoomId(7))
        .finish();

    let nudged = selected_occluder_edit_nudge(
        Some(entity),
        &ecs,
        RoomId(7),
        RoomLayer::Front,
        vec2(1.0, -2.0),
    );

    let Some((nudged_entity, old, new)) = nudged else {
        panic!("room entity should be eligible for an occluder edit nudge");
    };
    assert_eq!(nudged_entity, entity);
    assert_ne!(old, new);
    let OccluderSource::Geometry { offset, .. } = new.source else {
        panic!("geometry source should remain selected");
    };
    assert_eq!(offset, vec2(1.0, -2.0));
}

#[test]
fn occluder_aabb_handle_drag_resizes_geometry_without_changing_its_offset() {
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            position: Vec2::ZERO,
            pivot: Pivot::TopLeft,
            ..Default::default()
        })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 16.0,
                    height: 16.0,
                },
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .finish();
    let initial = *ecs.get::<Occluder>(entity).expect("authored occluder");
    let mut drag = OccluderHandleDragState::default();
    drag.begin(
        entity,
        entity,
        HandleAction::ResizeAabbBottomRight,
        initial,
        Vec2::ZERO,
    );

    apply_occluder_handle_drag(
        &drag,
        &mut ecs,
        vec2(8.0, 4.0),
        BoundsEditConfig {
            grid_size: 16.0,
            snap_enabled: false,
            shift_held: false,
        },
    );

    assert_eq!(
        ecs.get::<Occluder>(entity).map(|occluder| occluder.source),
        Some(OccluderSource::Geometry {
            shape: Shape2D::Aabb {
                width: 24.0,
                height: 20.0,
            },
            offset: Vec2::ZERO,
        }),
    );
}
