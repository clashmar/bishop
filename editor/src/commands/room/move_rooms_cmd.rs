use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::room::room_lifecycle_utils::applies_in_world;
use crate::editor_global::with_editor;
use crate::world::coord::overlaps_existing_rooms;
use crate::world::rebuild_room_adjacency;
use bishop::prelude::Vec2;
use engine_core::ecs::{Entity, Transform};
use engine_core::game::Game;
use engine_core::worlds::{RoomId, World, WorldId};
use std::collections::HashSet;

#[derive(Debug)]
struct RoomPositionChange {
    room_id: RoomId,
    from: Vec2,
    to: Vec2,
}

#[derive(Debug)]
struct EntityPositionChange {
    entity: Entity,
    from: Vec2,
    to: Vec2,
}

#[derive(Debug)]
struct MoveSnapshot {
    rooms: Vec<RoomPositionChange>,
    entities: Vec<EntityPositionChange>,
}

/// Moves a group of rooms and their world-space entities as one undoable action.
#[derive(Debug)]
pub struct MoveRoomsCmd {
    world_id: WorldId,
    room_ids: Vec<RoomId>,
    delta: Vec2,
    snapshot: Option<MoveSnapshot>,
}

impl MoveRoomsCmd {
    /// Creates a room-group movement command for the provided world-space delta.
    pub fn new(world_id: WorldId, mut room_ids: Vec<RoomId>, delta: Vec2) -> Self {
        room_ids.sort_unstable();
        room_ids.dedup();
        Self {
            world_id,
            room_ids,
            delta,
            snapshot: None,
        }
    }

    pub(crate) fn can_move(world: &World, room_ids: &[RoomId], delta: Vec2) -> bool {
        if room_ids.is_empty()
            || delta == Vec2::ZERO
            || !delta.x.is_finite()
            || !delta.y.is_finite()
            || !world.grid_size.is_finite()
            || world.grid_size <= 0.0
        {
            return false;
        }
        let selected: HashSet<RoomId> = room_ids.iter().copied().collect();
        if selected
            .iter()
            .any(|room_id| world.get_room(*room_id).is_none())
        {
            return false;
        }

        let stationary_bounds: Vec<(Vec2, Vec2)> = world
            .rooms()
            .iter()
            .filter(|room| !selected.contains(&room.id))
            .map(|room| (room.position, room.size))
            .collect();
        selected.iter().all(|room_id| {
            let Some(room) = world.get_room(*room_id) else {
                return false;
            };
            !overlaps_existing_rooms(
                (room.position + delta) / world.grid_size,
                room.size,
                &stationary_bounds,
                world.grid_size,
            )
        })
    }

    fn capture(
        game: &mut Game,
        world_id: WorldId,
        room_ids: &[RoomId],
        delta: Vec2,
    ) -> Option<MoveSnapshot> {
        if game.current_world_id != Some(world_id) {
            return None;
        }
        let world = game.get_world(world_id)?;
        if !Self::can_move(world, room_ids, delta) {
            return None;
        }

        let rooms: Vec<RoomPositionChange> = room_ids
            .iter()
            .map(|room_id| {
                let room = world.get_room(*room_id)?;
                Some(RoomPositionChange {
                    room_id: *room_id,
                    from: room.position,
                    to: room.position + delta,
                })
            })
            .collect::<Option<_>>()?;
        let entities = room_ids
            .iter()
            .flat_map(|room_id| {
                game.ecs
                    .entities_in_room(*room_id)
                    .iter()
                    .filter_map(|&entity| {
                        let transform = game.ecs.get::<Transform>(entity)?;
                        Some(EntityPositionChange {
                            entity,
                            from: transform.position,
                            to: transform.position + delta,
                        })
                    })
            })
            .collect();

        Some(MoveSnapshot { rooms, entities })
    }

    fn apply(&self, forward: bool) {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        with_editor(|editor| {
            if editor.game.current_world_id != Some(self.world_id) {
                return;
            }
            let can_apply = editor
                .game
                .get_world(self.world_id)
                .is_some_and(|world| {
                    snapshot
                        .rooms
                        .iter()
                        .all(|change| world.get_room(change.room_id).is_some())
                });
            if !can_apply {
                return;
            }
            {
                let Some(world) = editor.game.get_world_mut(self.world_id) else {
                    return;
                };
                for change in &snapshot.rooms {
                    let Some(room) = world.get_room_mut(change.room_id) else {
                        return;
                    };
                    room.position = if forward { change.to } else { change.from };
                }
                rebuild_room_adjacency(world);
                world.rebuild_room_grid();
            }
            let transforms = editor.game.ecs.get_store_mut::<Transform>();
            for change in &snapshot.entities {
                if let Some(transform) = transforms.get_mut(change.entity) {
                    transform.position = if forward { change.to } else { change.from };
                }
            }
        });
    }
}

impl EditorCommand for MoveRoomsCmd {
    fn execute(&mut self) {
        if self.snapshot.is_none() {
            let snapshot = with_editor(|editor| {
                Self::capture(&mut editor.game, self.world_id, &self.room_ids, self.delta)
            });
            let Some(snapshot) = snapshot else {
                return;
            };
            self.snapshot = Some(snapshot);
        }
        self.apply(true);
    }

    fn undo(&mut self) {
        self.apply(false);
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        applies_in_world(self.world_id, current_mode)
    }
}
