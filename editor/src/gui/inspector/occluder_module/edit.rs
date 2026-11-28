use engine_core::ecs::Entity;

use crate::gui::inspector::edit_mode::{
    InspectorEditKind,
    active_edit_entity,
    clear_edit_mode,
    toggle_edit_mode,
};

/// Returns the entity currently using occluder geometry edit mode.
pub fn occluder_edit_entity() -> Option<Entity> {
    active_edit_entity(InspectorEditKind::Occluder)
}

/// Returns true when the given entity owns occluder geometry edit mode.
pub fn is_occluder_edit_active_for(entity: Entity) -> bool {
    occluder_edit_entity() == Some(entity)
}

/// Toggles direct occluder geometry editing for an entity.
pub fn toggle_occluder_edit(entity: Entity) -> bool {
    toggle_edit_mode(InspectorEditKind::Occluder, entity)
}

/// Clears occluder edit mode when the given entity owns it.
pub fn clear_occluder_edit(entity: Entity) {
    clear_edit_mode(InspectorEditKind::Occluder, entity);
}

#[cfg(test)]
mod tests {
    use super::{is_occluder_edit_active_for, occluder_edit_entity, toggle_occluder_edit};
    use crate::gui::inspector::edit_mode::clear_all_edit_modes;
    use engine_core::ecs::Entity;

    #[test]
    fn occluder_edit_mode_is_owned_by_one_entity_at_a_time() {
        let first = Entity(71);
        let second = Entity(72);
        clear_all_edit_modes();

        assert!(toggle_occluder_edit(first));
        assert_eq!(occluder_edit_entity(), Some(first));
        assert!(toggle_occluder_edit(second));
        assert!(!is_occluder_edit_active_for(first));
        assert!(is_occluder_edit_active_for(second));

        clear_all_edit_modes();
    }
}
