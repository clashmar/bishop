use bishop::prelude::Vec2;
use engine_core::ecs::{Ecs, Entity, Occluder, OccluderSource, Transform};
use engine_core::worlds::{RoomId, RoomLayer};

use crate::app::EditorMode;
use crate::commands::scene::{ComponentTransientState, UpdateComponentCmd};
use crate::gui::inspector::occluder_module::edit::is_occluder_edit_active_for;
use crate::room::bounds_edit::{BoundsEditConfig, HandleAction, hit_test_handles};
use crate::room::selection::can_select_entity_in_room_layer;
use crate::room::shape_geometry_edit::{ShapeGeometry, apply_shape_handle_drag, compute_handles};

#[derive(Default)]
pub(crate) struct OccluderHandleDragState {
    pub dragging: bool,
    pub entity: Option<Entity>,
    pub transform_entity: Option<Entity>,
    pub action: Option<HandleAction>,
    pub initial_occluder: Option<Occluder>,
    pub drag_start: Vec2,
}

impl OccluderHandleDragState {
    pub fn begin(
        &mut self,
        entity: Entity,
        transform_entity: Entity,
        action: HandleAction,
        initial_occluder: Occluder,
        drag_start: Vec2,
    ) {
        self.dragging = true;
        self.entity = Some(entity);
        self.transform_entity = Some(transform_entity);
        self.action = Some(action);
        self.initial_occluder = Some(initial_occluder);
        self.drag_start = drag_start;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

pub(crate) fn selected_occluder_handle_hit(
    selected_entity: Option<Entity>,
    ecs: &Ecs,
    mouse_world: Vec2,
    grid_size: f32,
) -> Option<(Entity, HandleAction, Occluder)> {
    let entity = selected_entity?;
    let occluder = ecs.get_store::<Occluder>().get(entity).copied()?;
    let transform = ecs.get_store::<Transform>().get(entity)?;
    let geometry = geometry_data(occluder.source)?;
    let handles = compute_handles(transform.position, transform.pivot, geometry, grid_size);
    let handle_index = hit_test_handles(mouse_world, &handles)?;

    Some((entity, handles[handle_index].action, occluder))
}

pub(crate) fn selected_occluder_edit_nudge(
    selected_entity: Option<Entity>,
    ecs: &Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    step: Vec2,
) -> Option<(Entity, Occluder, Occluder)> {
    let entity = selected_entity?;
    if !can_select_entity_in_room_layer(ecs, entity, room_id, layer) {
        return None;
    }

    let old_occluder = *ecs.get_store::<Occluder>().get(entity)?;
    let mut new_occluder = old_occluder;
    let OccluderSource::Geometry { offset, .. } = &mut new_occluder.source else {
        return None;
    };
    *offset += step;

    Some((entity, old_occluder, new_occluder))
}

pub(crate) fn apply_occluder_handle_drag(
    drag: &OccluderHandleDragState,
    ecs: &mut Ecs,
    mouse_world: Vec2,
    config: BoundsEditConfig,
) {
    let (Some(entity), Some(transform_entity), Some(initial), Some(action)) = (
        drag.entity,
        drag.transform_entity,
        drag.initial_occluder,
        drag.action,
    ) else {
        return;
    };
    let Some(transform) = ecs.get_store::<Transform>().get(transform_entity).copied() else {
        return;
    };
    let Some(occluder) = ecs.get_store_mut::<Occluder>().get_mut(entity) else {
        return;
    };
    let Some(initial_geometry) = geometry_data(initial.source) else {
        return;
    };

    let edited_geometry = apply_shape_handle_drag(
        initial_geometry,
        transform,
        action,
        drag.drag_start,
        mouse_world,
        config,
    );
    *occluder = initial;
    set_geometry(&mut occluder.source, edited_geometry);
}

pub(crate) fn finished_occluder_change(
    drag: &OccluderHandleDragState,
    ecs: &Ecs,
) -> Option<(Entity, Occluder, Occluder)> {
    let entity = drag.entity?;
    let old_occluder = drag.initial_occluder?;
    let new_occluder = *ecs.get_store::<Occluder>().get(entity)?;
    (new_occluder != old_occluder).then_some((entity, old_occluder, new_occluder))
}

pub(crate) struct OccluderDragStep {
    pub consumed: bool,
    pub commit: Option<(Entity, Occluder, Occluder)>,
}

pub(crate) fn step_active_occluder_drag(
    drag: &mut OccluderHandleDragState,
    ecs: &mut Ecs,
    mouse_world: Vec2,
    mouse_down: bool,
    mouse_released: bool,
    config: BoundsEditConfig,
) -> OccluderDragStep {
    if !drag.dragging {
        return OccluderDragStep {
            consumed: false,
            commit: None,
        };
    }

    if mouse_down {
        apply_occluder_handle_drag(drag, ecs, mouse_world, config);
    }

    let commit = if mouse_released {
        let change = finished_occluder_change(drag, ecs);
        drag.clear();
        change
    } else {
        None
    };
    OccluderDragStep {
        consumed: true,
        commit,
    }
}

pub(crate) fn try_intercept_occluder_handle(
    selected_entity: Option<Entity>,
    ecs: &Ecs,
    mouse_world: Vec2,
    grid_size: f32,
) -> Option<(Entity, HandleAction, Occluder)> {
    let entity = selected_entity?;
    if !is_occluder_edit_active_for(entity) {
        return None;
    }
    selected_occluder_handle_hit(Some(entity), ecs, mouse_world, grid_size)
}

pub(crate) fn try_start_occluder_handle_on_click(
    entity: Entity,
    ecs: &Ecs,
    mouse_world: Vec2,
    grid_size: f32,
) -> Option<(Entity, HandleAction, Occluder)> {
    selected_occluder_handle_hit(Some(entity), ecs, mouse_world, grid_size)
}

pub(crate) fn occluder_update_command(
    entity: Entity,
    old_occluder: Occluder,
    new_occluder: Occluder,
    mode: EditorMode,
) -> Box<UpdateComponentCmd> {
    let old_ron = ron::to_string(&old_occluder).expect("Occluder RON serialize");
    let new_ron = ron::to_string(&new_occluder).expect("Occluder RON serialize");
    Box::new(UpdateComponentCmd::new(
        entity,
        mode,
        Occluder::TYPE_NAME,
        old_ron,
        new_ron,
        ComponentTransientState::None,
        ComponentTransientState::None,
    ))
}

pub(crate) fn apply_occluder_edit_nudge(
    selected_entity: Option<Entity>,
    ecs: &mut Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    step: Vec2,
) -> Option<Box<UpdateComponentCmd>> {
    let (entity, old_occluder, new_occluder) =
        selected_occluder_edit_nudge(selected_entity, ecs, room_id, layer, step)?;
    *ecs.get_store_mut::<Occluder>().get_mut(entity)? = new_occluder;
    Some(occluder_update_command(
        entity,
        old_occluder,
        new_occluder,
        EditorMode::Room(room_id),
    ))
}

pub(crate) fn geometry_data(source: OccluderSource) -> Option<ShapeGeometry> {
    let OccluderSource::Geometry { shape, offset } = source else {
        return None;
    };
    Some(ShapeGeometry { shape, offset })
}

fn set_geometry(source: &mut OccluderSource, geometry: ShapeGeometry) {
    if let OccluderSource::Geometry { shape, offset } = source {
        *shape = geometry.shape;
        *offset = geometry.offset;
    }
}

#[cfg(test)]
#[path = "tests/occluder_drag_tests.rs"]
mod tests;
