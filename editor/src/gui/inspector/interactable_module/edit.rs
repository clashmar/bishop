use bishop::prelude::Vec2;
use engine_core::ecs::{Entity, Interactable, InteractableShape};

use crate::gui::inspector::edit_mode::{
    InspectorEditKind,
    active_edit_entity,
    clear_edit_mode,
    toggle_edit_mode,
};
use crate::room::bounds_edit::{Handle, compute_circle_handles, compute_rect_handles};

/// Returns the entity currently using interactable edit mode.
pub fn interactable_edit_entity() -> Option<Entity> {
    active_edit_entity(InspectorEditKind::Interactable)
}

/// Returns true when the given entity owns interactable edit mode.
pub fn is_interactable_edit_active_for(entity: Entity) -> bool {
    interactable_edit_entity() == Some(entity)
}

/// Toggles interactable edit mode ownership for an entity.
pub fn toggle_interactable_edit(entity: Entity) -> bool {
    toggle_edit_mode(InspectorEditKind::Interactable, entity)
}

/// Clears interactable edit mode when the given entity owns it.
pub fn clear_interactable_edit(entity: Entity) {
    clear_edit_mode(InspectorEditKind::Interactable, entity);
}

/// Computes handle positions for the given interactable shape.
pub fn compute_handles(
    transform_position: Vec2,
    interactable: &Interactable,
    grid_size: f32,
) -> Vec<Handle> {
    match interactable.shape() {
        InteractableShape::Circle => {
            compute_circle_handles(interactable.center_at(transform_position), interactable.radius, grid_size)
        }
        InteractableShape::Rect => {
            compute_rect_handles(interactable.bounds_at(transform_position), grid_size)
        }
    }
}
