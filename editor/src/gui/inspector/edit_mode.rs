use engine_core::ecs::Entity;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InspectorEditKind {
    Collider,
    Interactable,
    Occluder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ActiveEditMode {
    kind: InspectorEditKind,
    entity: Entity,
}

thread_local! {
    static ACTIVE_EDIT_MODE: Cell<Option<ActiveEditMode>> = const { Cell::new(None) };
}

pub(crate) fn active_edit_entity(kind: InspectorEditKind) -> Option<Entity> {
    ACTIVE_EDIT_MODE.with(|active| {
        active
            .get()
            .filter(|mode| mode.kind == kind)
            .map(|mode| mode.entity)
    })
}

pub(crate) fn toggle_edit_mode(kind: InspectorEditKind, entity: Entity) -> bool {
    ACTIVE_EDIT_MODE.with(|active| {
        let next = match active.get() {
            Some(current) if current.kind == kind && current.entity == entity => None,
            _ => Some(ActiveEditMode { kind, entity }),
        };
        active.set(next);
        next.is_some()
    })
}

pub(crate) fn clear_edit_mode(kind: InspectorEditKind, entity: Entity) {
    ACTIVE_EDIT_MODE.with(|active| {
        if active.get() == Some(ActiveEditMode { kind, entity }) {
            active.set(None);
        }
    });
}

pub(crate) fn clear_all_edit_modes() {
    ACTIVE_EDIT_MODE.with(|active| active.set(None));
}

#[cfg(test)]
mod tests {
    use super::{
        InspectorEditKind,
        active_edit_entity,
        clear_edit_mode,
        clear_all_edit_modes,
        toggle_edit_mode,
    };
    use engine_core::ecs::Entity;

    #[test]
    fn toggling_a_different_mode_replaces_the_active_edit_owner() {
        let entity = Entity(41);
        clear_all_edit_modes();

        assert!(toggle_edit_mode(InspectorEditKind::Collider, entity));
        assert!(toggle_edit_mode(InspectorEditKind::Occluder, entity));

        assert_eq!(active_edit_entity(InspectorEditKind::Collider), None);
        assert_eq!(active_edit_entity(InspectorEditKind::Occluder), Some(entity));

        clear_all_edit_modes();
    }

    #[test]
    fn clearing_one_kind_does_not_clear_a_different_active_kind() {
        let entity = Entity(42);
        clear_all_edit_modes();
        toggle_edit_mode(InspectorEditKind::Occluder, entity);

        clear_edit_mode(InspectorEditKind::Collider, entity);

        assert_eq!(active_edit_entity(InspectorEditKind::Occluder), Some(entity));
        clear_all_edit_modes();
    }
}
