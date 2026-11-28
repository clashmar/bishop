use bishop::prelude::*;
use engine_core::ecs::{ColliderData, Entity, Pivot};

use crate::gui::inspector::edit_mode::{
    InspectorEditKind,
    active_edit_entity,
    clear_edit_mode,
    toggle_edit_mode,
};
pub(crate) use crate::room::bounds_edit::BoundsEditConfig as ColliderEditConfig;
pub(crate) use crate::room::bounds_edit::{Handle, HandleAction, hit_test_handles};
use crate::room::shape_geometry_edit::{
    ShapeGeometry,
    compute_handles as compute_shape_handles,
};

/// Returns the entity currently using collider edit mode.
pub fn collider_edit_entity() -> Option<Entity> {
    active_edit_entity(InspectorEditKind::Collider)
}

/// Returns true when the given entity owns collider edit mode.
pub fn is_collider_edit_active_for(entity: Entity) -> bool {
    collider_edit_entity() == Some(entity)
}

/// Toggles collider edit mode ownership for an entity.
pub fn toggle_collider_edit(entity: Entity) -> bool {
    toggle_edit_mode(InspectorEditKind::Collider, entity)
}

/// Clears collider edit mode when the given entity owns it.
pub fn clear_collider_edit(entity: Entity) {
    clear_edit_mode(InspectorEditKind::Collider, entity);
}

/// Computes handle positions for the given collider shape.
pub fn compute_handles(
    transform_position: Vec2,
    pivot: Pivot,
    collider: &ColliderData,
    grid_size: f32,
) -> Vec<Handle> {
    compute_shape_handles(
        transform_position,
        pivot,
        ShapeGeometry {
            shape: collider.shape,
            offset: collider.offset,
        },
        grid_size,
    )
}
