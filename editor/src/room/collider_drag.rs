use bishop::prelude::Vec2;
use engine_core::ecs::{Collider, Ecs, Entity, Transform};
use engine_core::rendering::resolve_visual_entity;
use engine_core::worlds::{RoomId, RoomLayer};

use crate::app::EditorMode;
use crate::commands::scene::{ComponentTransientState, UpdateComponentCmd};
use crate::gui::inspector::collider_module::collider_edit_target;
use crate::gui::inspector::collider_module::edit::{
    compute_handles,
    hit_test_handles,
    is_collider_edit_active_for,
    ColliderEditConfig,
    HandleAction,
};
use crate::room::selection::can_select_entity_in_room_layer;
use crate::room::shape_geometry_edit::{
    ShapeGeometry,
    apply_shape_handle_drag,
};
#[cfg(test)]
use crate::room::shape_geometry_edit::{
    resized_aabb,
    resized_aabb_uniform,
    resized_capsule,
    resized_circle,
};

#[derive(Default)]
pub(crate) struct ColliderHandleDragState {
    /// Whether a collider handle drag is currently active.
    pub dragging: bool,
    /// The entity that owns the Collider component.
    pub entity: Option<Entity>,
    /// The entity whose Transform is used for positioning.
    pub transform_entity: Option<Entity>,
    /// The action of the collider handle currently being dragged.
    pub action: Option<HandleAction>,
    /// The initial collider state before the handle drag began.
    pub initial_collider: Option<Collider>,
    /// Mouse world position at the start of the collider handle drag.
    pub drag_start: Vec2,
}

impl ColliderHandleDragState {
    pub fn begin(
        &mut self,
        entity: Entity,
        transform_entity: Entity,
        action: HandleAction,
        initial_collider: Collider,
        drag_start: Vec2,
    ) {
        self.dragging = true;
        self.entity = Some(entity);
        self.transform_entity = Some(transform_entity);
        self.action = Some(action);
        self.initial_collider = Some(initial_collider);
        self.drag_start = drag_start;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Checks if a collider handle was hit on the selected entity.
pub(crate) fn selected_collider_handle_hit(
    selected_entity: Option<Entity>,
    ecs: &Ecs,
    mouse_world: Vec2,
    grid_size: f32,
) -> Option<(Entity, HandleAction, Collider)> {
    let entity = selected_entity?;
    let visual_entity = resolve_visual_entity(ecs, entity);
    let collider = ecs.get_store::<Collider>().get(visual_entity)?.clone();
    let transform = ecs.get_store::<Transform>().get(entity)?;
    let target = collider_edit_target(visual_entity);
    let collider_data = collider.effective_data_for_target(&target);
    let handles = compute_handles(transform.position, transform.pivot, &collider_data, grid_size);
    let index = hit_test_handles(mouse_world, &handles)?;

    Some((visual_entity, handles[index].action, collider))
}

/// Nudges the collider offset for the selected entity.
pub(crate) fn selected_collider_edit_nudge(
    selected_entity: Option<Entity>,
    ecs: &Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    step: Vec2,
) -> Option<(Entity, Collider, Collider)> {
    let entity = selected_entity?;
    if !can_select_entity_in_room_layer(ecs, entity, room_id, layer) {
        return None;
    }

    let visual_entity = resolve_visual_entity(ecs, entity);
    let old_collider = ecs.get_store::<Collider>().get(visual_entity)?.clone();
    let target = collider_edit_target(visual_entity);
    let mut new_collider = old_collider.clone();
    new_collider.mutate_target(target, |data| data.offset += step);
    Some((visual_entity, old_collider, new_collider))
}

pub(crate) fn apply_handle_drag(
    drag: &ColliderHandleDragState,
    ecs: &mut Ecs,
    mouse_world: Vec2,
    config: ColliderEditConfig,
) {
    let (Some(entity), Some(transform_entity), Some(initial), Some(action)) = (
        drag.entity,
        drag.transform_entity,
        drag.initial_collider.clone(),
        drag.action,
    )
    else {
        return;
    };

    let transform = ecs.get_store::<Transform>().get(transform_entity).copied();
    if let (Some(transform), Some(collider)) = (
        transform,
        ecs.get_store_mut::<Collider>().get_mut(entity),
    ) {
        let target = collider_edit_target(entity);
        let mut target_data = initial.effective_data_for_target(&target);
        let edited = apply_shape_handle_drag(
            ShapeGeometry {
                shape: target_data.shape,
                offset: target_data.offset,
            },
            transform,
            action,
            drag.drag_start,
            mouse_world,
            config,
        );
        target_data.shape = edited.shape;
        target_data.offset = edited.offset;

        *collider = initial;
        collider.mutate_target(target, |data| *data = target_data);
    }
}

pub(crate) fn finished_collider_change(
    drag: &ColliderHandleDragState,
    ecs: &Ecs,
) -> Option<(Entity, Collider, Collider)> {
    let entity = drag.entity?;
    let old_collider = drag.initial_collider.clone()?;
    let new_collider = ecs.get_store::<Collider>().get(entity)?.clone();
    if new_collider == old_collider {
        return None;
    }

    Some((entity, old_collider, new_collider))
}

/// Result of stepping an active collider handle drag.
pub(crate) struct ColliderDragStep {
    /// Whether the drag consumed input this frame.
    pub consumed: bool,
    /// Finished change to commit, if the drag ended this frame.
    pub commit: Option<(Entity, Collider, Collider)>,
}

/// Advances the active collider handle drag by one frame.
pub(crate) fn step_active_collider_drag(
    drag: &mut ColliderHandleDragState,
    ecs: &mut Ecs,
    mouse_world: Vec2,
    mouse_down: bool,
    mouse_released: bool,
    config: ColliderEditConfig,
) -> ColliderDragStep {
    if !drag.dragging {
        return ColliderDragStep { consumed: false, commit: None };
    }

    if mouse_down {
        apply_handle_drag(drag, ecs, mouse_world, config);
    }

    let commit = if mouse_released {
        let result = finished_collider_change(drag, ecs);
        drag.clear();
        result
    } else {
        None
    };

    ColliderDragStep { consumed: true, commit }
}

/// Checks if a collider handle was clicked on the currently selected entity.
pub(crate) fn try_intercept_collider_handle(
    selected_entity: Option<Entity>,
    ecs: &Ecs,
    mouse_world: Vec2,
    grid_size: f32,
) -> Option<(Entity, HandleAction, Collider)> {
    if selected_entity.is_some_and(|e| is_collider_edit_active_for(resolve_visual_entity(ecs, e))) {
        selected_collider_handle_hit(selected_entity, ecs, mouse_world, grid_size)
    } else {
        None
    }
}

/// Checks if a handle was clicked on a specific entity that has a collider.
pub(crate) fn try_start_collider_handle_on_click(
    entity: Entity,
    ecs: &Ecs,
    mouse_world: Vec2,
    grid_size: f32,
) -> Option<(Entity, HandleAction, Collider)> {
    let visual_entity = resolve_visual_entity(ecs, entity);
    let collider = ecs.get_store::<Collider>().get(visual_entity)?.clone();
    let transform = ecs.get_store::<Transform>().get(entity)?;
    let target = collider_edit_target(visual_entity);
    let collider_data = collider.effective_data_for_target(&target);
    let handles = compute_handles(transform.position, transform.pivot, &collider_data, grid_size);
    let index = hit_test_handles(mouse_world, &handles)?;
    Some((visual_entity, handles[index].action, collider))
}

/// Creates an undo command for a collider change.
pub(crate) fn collider_update_command(
    entity: Entity,
    old_collider: Collider,
    new_collider: Collider,
    mode: EditorMode,
) -> Box<UpdateComponentCmd> {
    let old_ron = ron::to_string(&old_collider).expect("Collider RON serialize");
    let new_ron = ron::to_string(&new_collider).expect("Collider RON serialize");
    Box::new(UpdateComponentCmd::new(
        entity,
        mode,
        Collider::TYPE_NAME,
        old_ron,
        new_ron,
        ComponentTransientState::None,
        ComponentTransientState::None,
    ))
}

/// Applies a collider edit nudge and returns the undo command, or None if not applicable.
pub(crate) fn apply_collider_edit_nudge(
    selected_entity: Option<Entity>,
    ecs: &mut Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    step: Vec2,
) -> Option<Box<UpdateComponentCmd>> {
    let (entity, old_collider, new_collider) =
        selected_collider_edit_nudge(selected_entity, ecs, room_id, layer, step)?;
    if let Some(collider) = ecs.get_store_mut::<Collider>().get_mut(entity) {
        *collider = new_collider.clone();
    }
    Some(collider_update_command(
        entity,
        old_collider,
        new_collider,
        EditorMode::Room(room_id),
    ))
}

#[cfg(test)]
pub(crate) fn resized_aabb_collider(
    initial: Collider,
    transform: Transform,
    action: HandleAction,
    delta: Vec2,
) -> Option<Collider> {
    resized_aabb(shape_geometry(initial), transform, action, delta).map(collider_from_geometry)
}

/// Resizes an AABB collider uniformly from center (square aspect ratio).
#[cfg(test)]
pub(crate) fn resized_aabb_collider_uniform(
    initial: Collider,
    transform: Transform,
    action: HandleAction,
    delta: Vec2,
) -> Option<Collider> {
    resized_aabb_uniform(shape_geometry(initial), transform, action, delta)
        .map(collider_from_geometry)
}

#[cfg(test)]
pub(crate) fn resized_circle_collider(
    initial: Collider,
    transform: Transform,
    drag_start: Vec2,
    mouse_world: Vec2,
) -> Option<Collider> {
    resized_circle(
        shape_geometry(initial),
        transform,
        drag_start,
        mouse_world,
    )
    .map(collider_from_geometry)
}

#[cfg(test)]
pub(crate) fn resized_capsule_collider(
    initial: Collider,
    transform: Transform,
    action: HandleAction,
    delta: Vec2,
) -> Option<Collider> {
    resized_capsule(shape_geometry(initial), transform, action, delta).map(collider_from_geometry)
}

#[cfg(test)]
fn shape_geometry(collider: Collider) -> ShapeGeometry {
    ShapeGeometry {
        shape: collider.shape,
        offset: collider.offset,
    }
}

#[cfg(test)]
fn collider_from_geometry(geometry: ShapeGeometry) -> Collider {
    Collider {
        shape: geometry.shape,
        offset: geometry.offset,
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "tests/collider_drag_tests.rs"]
mod tests;
