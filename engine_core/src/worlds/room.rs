pub mod grid_navigation;

use crate::constants::{lighting, world};
use crate::ecs::ecs::Ecs;
use crate::ecs::{AudioSource, Entity, Name, Pivot, RoomCamera, Singleton, Transform};
use crate::scripting::event_tags::event_tag::EventTag;
use crate::tiles::tilemap::TileMap;
use crate::worlds::room_layers::{RoomLayer, RoomLayers};
use crate::worlds::RoomDirectionalLight;
use bishop::prelude::*;
use serde::{Deserialize, Serialize};
use serde_with::FromInto;
use serde_with::serde_as;
use std::collections::HashSet;

/// Identifier for a room, globally unique across all worlds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct RoomId(pub usize);

impl std::ops::Deref for RoomId {
    type Target = usize;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for RoomId {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[serde_as]
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Room {
    pub id: RoomId,
    pub name: String,
    /// Top-left corner of the room in absolute world-space pixels.
    #[serde_as(as = "FromInto<[f32; 2]>")]
    pub position: Vec2,
    /// Room dimensions in grid units.
    #[serde_as(as = "FromInto<[f32; 2]>")]
    pub size: Vec2,
    pub exits: Vec<Exit>,
    pub adjacent_rooms: Vec<RoomId>,
    pub tags: Vec<EventTag>,
    pub variants: Vec<RoomVariant>,
    pub darkness: f32,
    /// Room ambient color.
    #[serde_as(as = "FromInto<[f32; 4]>")]
    pub ambient_color: Color,
    /// Room exposure multiplier.
    pub exposure: f32,
    /// Optional room-wide directional light.
    #[serde(default)]
    pub directional_light: RoomDirectionalLight,
    pub singleton: Entity,
}

/// Layer-aware exit marker facing a neighboring room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomFacingExit {
    pub world_grid_position: Vec2,
    pub direction: ExitDirection,
    pub layer: RoomLayer,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            id: RoomId::default(),
            name: String::new(),
            position: Vec2::ZERO,
            size: Vec2::ZERO,
            exits: vec![],
            adjacent_rooms: vec![],
            tags: vec![],
            variants: vec![],
            darkness: lighting::DEFAULT_ROOM_DARKNESS,
            ambient_color: lighting::DEFAULT_ROOM_AMBIENT_COLOR,
            exposure: lighting::DEFAULT_ROOM_EXPOSURE,
            directional_light: RoomDirectionalLight::default(),
            singleton: Entity::default(),
        }
    }
}

impl Room {
    /// Common prefix for auto-generated camera entity names.
    pub const CAMERA_PREFIX: &'static str = "Camera ";

    /// Creates a new room with the given pre-allocated room ID.
    pub fn new(ecs: &mut Ecs, room_id: RoomId, grid_size: f32) -> Self {
        let first_variant = RoomVariant {
            id: "default".to_string(),
            tilemap: TileMap::new(
                world::DEFAULT_ROOM_SIZE.x as usize,
                world::DEFAULT_ROOM_SIZE.y as usize,
            ),
            ..Default::default()
        };

        let room = Room {
            id: room_id,
            name: "untitled".to_string(),
            position: world::DEFAULT_ROOM_POSITION,
            size: world::DEFAULT_ROOM_SIZE,
            exits: vec![],
            adjacent_rooms: vec![],
            tags: vec![],
            variants: vec![first_variant],
            darkness: lighting::DEFAULT_ROOM_DARKNESS,
            ambient_color: lighting::DEFAULT_ROOM_AMBIENT_COLOR,
            exposure: lighting::DEFAULT_ROOM_EXPOSURE,
            directional_light: RoomDirectionalLight::default(),
            singleton: Self::create_room_singleton_entity(ecs, room_id),
        };

        Room::create_camera_entity(ecs, room.id, room.position, grid_size);
        room
    }

    /// Returns the room rectangle in world space.
    pub fn world_rect(&self, grid_size: f32) -> Rect {
        Rect::new(
            self.position.x,
            self.position.y,
            self.size.x * grid_size,
            self.size.y * grid_size,
        )
    }

    /// Links this room's exits to adjacent rooms based on exit positions.
    pub fn link_room_exits(&mut self, other_rooms: &[&Room], grid_size: f32) {
        let epsilon = 0.01; // tolerance for floating-point comparisons

        for exit in self.exits.iter_mut() {
            exit.target_room_id = None;

            // Local to world position
            let exit_world_pos = (self.position / grid_size) + exit.position;

            'other_rooms: for other_room in other_rooms.iter() {
                for other_exit in &other_room.exits {
                    // World position of the other room's exit
                    let other_world_pos = (other_room.position / grid_size) + other_exit.position;

                    let linked = exit.layer == other_exit.layer && match exit.direction {
                        ExitDirection::Up => {
                            other_exit.direction == ExitDirection::Down
                                && (exit_world_pos.y - (other_world_pos.y - 1.0)).abs() < epsilon
                                && (exit_world_pos.x - other_world_pos.x).abs() < epsilon
                        }
                        ExitDirection::Down => {
                            other_exit.direction == ExitDirection::Up
                                && (exit_world_pos.y - 1.0 - other_world_pos.y).abs() < epsilon
                                && (exit_world_pos.x - other_world_pos.x).abs() < epsilon
                        }
                        ExitDirection::Left => {
                            other_exit.direction == ExitDirection::Right
                                && (exit_world_pos.x - other_world_pos.x + 1.0).abs() < epsilon
                                && (exit_world_pos.y - other_world_pos.y).abs() < epsilon
                        }
                        ExitDirection::Right => {
                            other_exit.direction == ExitDirection::Left
                                && (exit_world_pos.x - other_world_pos.x - 1.0).abs() < epsilon
                                && (exit_world_pos.y - other_world_pos.y).abs() < epsilon
                        }
                    };

                    if linked {
                        exit.target_room_id = Some(other_room.id);
                        break 'other_rooms;
                    }
                }
            }
        }
    }

    /// Returns the world exit positions for this room.
    pub fn world_exit_positions(&self, grid_size: f32) -> Vec<(Vec2, ExitDirection)> {
        self.exits
            .iter()
            .map(|exit| (self.position / grid_size + exit.position, exit.direction))
            .collect()
    }

    /// Returns exits from this room that face toward the target room.
    /// Only returns exits if the rooms are truly adjacent (sharing an edge).
    pub fn exits_facing_room(&self, target: &Room, grid_size: f32) -> Vec<RoomFacingExit> {
        let self_min = self.position;
        let self_max = self.position + self.size * grid_size;
        let target_min = target.position;
        let target_max = target.position + target.size * grid_size;

        let epsilon = 0.01;

        // Check for overlap on each axis (rooms must overlap on perpendicular axis to be adjacent)
        let x_overlap = self_min.x < target_max.x && self_max.x > target_min.x;
        let y_overlap = self_min.y < target_max.y && self_max.y > target_min.y;

        // Determine which edge of self faces target
        // Rooms must touch on one axis AND overlap on the perpendicular axis
        let facing_direction = if (self_max.y - target_min.y).abs() < epsilon && x_overlap {
            // Self's bottom edge touches target's top edge
            Some(ExitDirection::Down)
        } else if (self_min.y - target_max.y).abs() < epsilon && x_overlap {
            // Self's top edge touches target's bottom edge
            Some(ExitDirection::Up)
        } else if (self_max.x - target_min.x).abs() < epsilon && y_overlap {
            // Self's right edge touches target's left edge
            Some(ExitDirection::Right)
        } else if (self_min.x - target_max.x).abs() < epsilon && y_overlap {
            // Self's left edge touches target's right edge
            Some(ExitDirection::Left)
        } else {
            None
        };

        let facing = match facing_direction {
            Some(d) => d,
            None => return vec![],
        };

        self.exits
            .iter()
            .filter(|exit| exit.direction == facing)
            .map(|exit| RoomFacingExit {
                world_grid_position: self.position / grid_size + exit.position,
                direction: exit.direction,
                layer: exit.layer,
            })
            .collect()
    }

    /// Returns the next available camera name for a room.
    pub fn next_camera_name(ecs: &Ecs, room_id: RoomId) -> String {
        let name_store = ecs.get_store::<Name>();

        let mut used: HashSet<usize> = HashSet::new();

        for &entity in ecs.entities_in_room(room_id) {
            if let Some(name) = name_store.get(entity)
                && let Some(num_str) = name.strip_prefix(Self::CAMERA_PREFIX)
                && let Ok(num) = num_str.parse::<usize>()
                && num > 0
            {
                used.insert(num);
            }
        }

        let mut next_idx = 1;
        while used.contains(&next_idx) {
            next_idx += 1;
        }

        format!("{}{}", Self::CAMERA_PREFIX, next_idx)
    }

    /// Creates a camera entity with the given room and position.
    pub fn create_camera_entity(
        ecs: &mut Ecs,
        room_id: RoomId,
        position: Vec2,
        grid_size: f32,
    ) -> Entity {
        let name = Self::next_camera_name(ecs, room_id);
        ecs.create_entity()
            .with(Transform {
                position,
                pivot: Pivot::CenterLeft,
                ..Default::default()
            })
            .with(RoomCamera::new(room_id, grid_size))
            .with(Name(name))
            .with_current_room(room_id)
            .finish()
    }

    /// Creates the engine-managed singleton entity for a room.
    pub fn create_room_singleton_entity(ecs: &mut Ecs, room_id: RoomId) -> Entity {
        ecs.create_entity()
            .with(Singleton)
            .with(AudioSource::default())
            .with_current_room(room_id)
            .finish()
    }

    /// Returns the index of the current variant.
    pub fn current_variant_index(&self) -> usize {
        0
    }

    /// Returns a reference to the current variant of the room.
    pub fn current_variant(&self) -> &RoomVariant {
        &self.variants[self.current_variant_index()]
    }

    /// Returns a mutable reference to the current variant of the room.
    pub fn current_variant_mut(&mut self) -> &mut RoomVariant {
        let idx = self.current_variant_index();
        &mut self.variants[idx]
    }
}

#[serde_as]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct RoomVariant {
    pub id: String,
    #[serde_as(as = "FromInto<[f32; 4]>")]
    pub background: Color,
    pub tilemap: TileMap,
    pub layers: RoomLayers,
}

impl Default for RoomVariant {
    fn default() -> Self {
        Self {
            id: String::new(),
            background: Color::LIGHTGREY,
            tilemap: TileMap::new(10, 10),
            layers: RoomLayers::default(),
        }
    }
}

impl RoomVariant {
    pub fn draw_background<C: BishopContext>(
        &self,
        ctx: &mut C,
        room_position: Vec2,
        room_size: Vec2,
        grid_size: f32,
    ) {
        ctx.draw_rectangle(
            room_position.x,
            room_position.y,
            room_size.x * grid_size,
            room_size.y * grid_size,
            self.background,
        );
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExitDirection {
    #[default]
    Up,
    Right,
    Down,
    Left,
}

impl ExitDirection {
    /// Returns the opposite direction.
    pub fn opposite(&self) -> Self {
        match self {
            ExitDirection::Up => ExitDirection::Down,
            ExitDirection::Down => ExitDirection::Up,
            ExitDirection::Left => ExitDirection::Right,
            ExitDirection::Right => ExitDirection::Left,
        }
    }
}

#[serde_as]
#[derive(Serialize, Deserialize, Clone, Debug, Copy, Default, PartialEq)]
#[serde(default)]
pub struct Exit {
    #[serde_as(as = "FromInto<[f32; 2]>")]
    // Local grid coordinate
    pub position: Vec2,
    pub direction: ExitDirection,
    pub layer: RoomLayer,
    pub target_room_id: Option<RoomId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_tags_round_trip_through_ron() {
        let room = Room {
            id: RoomId(1),
            tags: vec![EventTag::Autosave, EventTag::Custom("hazardous".into())],
            ambient_color: Color::new(0.4, 0.5, 0.6, 1.0),
            exposure: 2.5,
            singleton: Entity(7),
            ..Default::default()
        };
        let ron = ron::ser::to_string_pretty(&room, ron::ser::PrettyConfig::new()).unwrap();
        let parsed: Room = ron::from_str(&ron).unwrap();
        assert_eq!(
            parsed.tags,
            vec![EventTag::Autosave, EventTag::Custom("hazardous".into())]
        );
        assert_eq!(parsed.ambient_color, room.ambient_color);
        assert_eq!(parsed.exposure, room.exposure);
    }

    #[test]
    fn room_tags_default_to_empty() {
        let room = Room::default();
        assert!(room.tags.is_empty());
    }

    #[test]
    fn default_room_uses_neutral_ambient_settings() {
        let room = Room::default();

        assert_eq!(room.darkness, lighting::DEFAULT_ROOM_DARKNESS);
        assert_eq!(room.ambient_color, lighting::DEFAULT_ROOM_AMBIENT_COLOR);
        assert_eq!(room.exposure, lighting::DEFAULT_ROOM_EXPOSURE);
        assert!(!room.directional_light.enabled);
    }

    #[test]
    fn new_when_creating_room_assigns_singleton() {
        let mut ecs = Ecs::default();
        let room = Room::new(&mut ecs, RoomId(1), 16.0);
        let singleton = room.singleton;

        assert!(ecs.has::<Singleton>(singleton));
        assert!(ecs.has::<AudioSource>(singleton));
        assert_eq!(room.darkness, lighting::DEFAULT_ROOM_DARKNESS);
        assert_eq!(room.ambient_color, lighting::DEFAULT_ROOM_AMBIENT_COLOR);
        assert_eq!(room.exposure, lighting::DEFAULT_ROOM_EXPOSURE);
    }

    #[test]
    fn deserialize_when_singleton_is_missing_returns_error() {
        let ron = r#"(
            id: (1),
            name: "test",
            position: [0.0, 0.0],
            size: [1.0, 1.0],
            exits: [],
            adjacent_rooms: [],
            tags: [],
            variants: [],
            darkness: 0.0,
            ambient_color: (1.0, 1.0, 1.0, 1.0),
            exposure: 1.0,
        )"#;

        let result: Result<Room, _> = ron::from_str(ron);

        assert!(result.is_err());
    }

    #[test]
    fn exits_facing_room_preserves_layer_metadata() {
        let grid_size = 16.0;
        let room_a = Room {
            id: RoomId(1),
            position: Vec2::ZERO,
            size: Vec2::new(4.0, 4.0),
            exits: vec![
                Exit {
                    position: Vec2::new(4.0, 1.0),
                    direction: ExitDirection::Right,
                    layer: RoomLayer::Front,
                    target_room_id: Some(RoomId(2)),
                },
                Exit {
                    position: Vec2::new(4.0, 1.0),
                    direction: ExitDirection::Right,
                    layer: RoomLayer::Back,
                    target_room_id: Some(RoomId(2)),
                },
            ],
            ..Default::default()
        };
        let room_b = Room {
            id: RoomId(2),
            position: Vec2::new(64.0, 0.0),
            size: Vec2::new(4.0, 4.0),
            ..Default::default()
        };

        assert_eq!(
            room_a.exits_facing_room(&room_b, grid_size),
            vec![
                RoomFacingExit {
                    world_grid_position: Vec2::new(4.0, 1.0),
                    direction: ExitDirection::Right,
                    layer: RoomLayer::Front,
                },
                RoomFacingExit {
                    world_grid_position: Vec2::new(4.0, 1.0),
                    direction: ExitDirection::Right,
                    layer: RoomLayer::Back,
                },
            ]
        );
    }
}
