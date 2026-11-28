use crate::app::EditorMode;
use crate::editor_global::with_editor;
use engine_core::ecs::{capture_entity, Ecs, Entity, EntitySnapshot, GroupSnapshot};
use engine_core::worlds::{RoomId, WorldId};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub(super) struct RoomEntityState {
    pub entities: Vec<Entity>,
    pub components: GroupSnapshot,
}

pub(super) fn capture_room_entities(
    ecs: &mut Ecs,
    room_id: RoomId,
    singleton: Entity,
) -> RoomEntityState {
    let mut entities: HashSet<Entity> = ecs.entities_in_room(room_id).iter().copied().collect();
    entities.insert(singleton);
    let mut entities: Vec<Entity> = entities.into_iter().collect();
    entities.sort_unstable();
    let components = entities
        .iter()
        .map(|entity| EntitySnapshot {
            entity: *entity,
            components: capture_entity(ecs, *entity),
        })
        .collect();

    RoomEntityState {
        entities,
        components,
    }
}

pub(super) fn applies_in_world(world_id: WorldId, current_mode: EditorMode) -> bool {
    match current_mode {
        EditorMode::World(current_world_id) => current_world_id == world_id,
        EditorMode::Room(_) => {
            with_editor(|editor| editor.game.current_world_id == Some(world_id))
        }
        _ => false,
    }
}
