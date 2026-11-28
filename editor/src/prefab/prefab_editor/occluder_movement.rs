use super::{PrefabEditor, PREFAB_EDITOR_GRID_SIZE};
use crate::app::EditorMode;
use crate::commands::scene::UpdateComponentCmd;
use crate::editor_global::push_command;
use crate::gui::inspector::collider_module::edit::ColliderEditConfig;
use crate::gui::inspector::occluder_module::edit::is_occluder_edit_active_for;
use crate::room::occluder_drag::{
    OccluderDragStep,
    occluder_update_command,
    step_active_occluder_drag,
    try_intercept_occluder_handle,
    try_start_occluder_handle_on_click,
};
use bishop::prelude::Vec2;
use engine_core::ecs::{Ecs, Entity, Occluder, OccluderSource};

impl PrefabEditor {
    pub(super) fn try_begin_active_occluder_drag(
        &mut self,
        ecs: &Ecs,
        mouse_world: Vec2,
    ) -> bool {
        if let Some((entity, action, occluder)) = try_intercept_occluder_handle(
            self.single_selected_entity(),
            ecs,
            mouse_world,
            PREFAB_EDITOR_GRID_SIZE,
        ) {
            self.drag_state.occluder_drag.begin(
                entity,
                entity,
                action,
                occluder,
                mouse_world,
            );
            return true;
        }
        false
    }

    pub(super) fn step_active_occluder_drag(
        &mut self,
        ecs: &mut Ecs,
        mouse_world: Vec2,
        mouse_down: bool,
        mouse_released: bool,
        config: ColliderEditConfig,
    ) -> bool {
        let result = step_active_occluder_drag(
            &mut self.drag_state.occluder_drag,
            ecs,
            mouse_world,
            mouse_down,
            mouse_released,
            config,
        );
        self.finish_occluder_drag(result)
    }

    pub(super) fn try_begin_occluder_drag_on_clicked_entity(
        &mut self,
        ecs: &Ecs,
        entity: Entity,
        mouse_world: Vec2,
    ) -> bool {
        if !self
            .single_selected_entity()
            .is_some_and(is_occluder_edit_active_for)
        {
            return false;
        }

        if let Some((occluder_entity, action, occluder)) = try_start_occluder_handle_on_click(
            entity,
            ecs,
            mouse_world,
            PREFAB_EDITOR_GRID_SIZE,
        ) {
            self.drag_state.occluder_drag.begin(
                occluder_entity,
                entity,
                action,
                occluder,
                mouse_world,
            );
            return true;
        }
        false
    }

    pub(super) fn try_nudge_active_occluder_bounds(
        &self,
        ecs: &mut Ecs,
        entity: Entity,
        delta: Vec2,
    ) -> Option<Box<UpdateComponentCmd>> {
        if !is_occluder_edit_active_for(entity) {
            return None;
        }

        let old_occluder = *ecs.get::<Occluder>(entity)?;
        let mut new_occluder = old_occluder;
        let OccluderSource::Geometry { offset, .. } = &mut new_occluder.source else {
            return None;
        };
        *offset += delta;
        *ecs.get_store_mut::<Occluder>().get_mut(entity)? = new_occluder;
        Some(occluder_update_command(
            entity,
            old_occluder,
            new_occluder,
            EditorMode::Prefab(self.prefab_id),
        ))
    }

    fn finish_occluder_drag(&self, result: OccluderDragStep) -> bool {
        if !result.consumed {
            return false;
        }

        if let Some((entity, old_occluder, new_occluder)) = result.commit {
            push_command(occluder_update_command(
                entity,
                old_occluder,
                new_occluder,
                EditorMode::Prefab(self.prefab_id),
            ));
        }
        true
    }
}
