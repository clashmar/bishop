use crate::ecs::ecs::Ecs;
use crate::ecs::entity::{get_children, Entity};
use crate::inspector_module;
use bishop::prelude::*;
use ecs_component::ecs_component;
use reflect_derive::Reflect;
use serde::{Deserialize, Serialize};
use serde_with::serde_as;

/// Transform component for entities.
#[ecs_component]
#[serde_as]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Reflect)]
#[serde(default)]
pub struct Transform {
    /// Whether the entity is visible when rendering.
    pub visible: bool,
    /// Entity position in absolute world-space pixels.
    #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
    pub position: Vec2,
    /// Pivot point for rendering. Defaults to BottomCenter.
    pub pivot: Pivot,
    /// Z order used for rendering and selection.
    pub z: i32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            visible: true,
            position: Vec2::ZERO,
            pivot: Pivot::default(),
            z: 0,
        }
    }
}
inspector_module!(
    Transform,
    removable = false,
    title = <Transform>::TYPE_NAME,
    tooltip = "Controls the entity's position, visibility, pivot, and draw order."
);

/// Pivot point for sprite rendering. Defines which point on the sprite
/// aligns with the entity's Transform position.
#[derive(Clone, Copy, Default, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum Pivot {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
}

impl Pivot {
    /// Returns normalized offset (0.0-1.0) where (0,0)=top-left, (1,1)=bottom-right.
    pub fn as_normalized(&self) -> Vec2 {
        match self {
            Pivot::TopLeft => Vec2::new(0.0, 0.0),
            Pivot::TopCenter => Vec2::new(0.5, 0.0),
            Pivot::TopRight => Vec2::new(1.0, 0.0),
            Pivot::CenterLeft => Vec2::new(0.0, 0.5),
            Pivot::Center => Vec2::new(0.5, 0.5),
            Pivot::CenterRight => Vec2::new(1.0, 0.5),
            Pivot::BottomLeft => Vec2::new(0.0, 1.0),
            Pivot::BottomCenter => Vec2::new(0.5, 1.0),
            Pivot::BottomRight => Vec2::new(1.0, 1.0),
        }
    }

    /// All variants for UI dropdowns.
    pub fn all() -> &'static [Pivot] {
        &[
            Pivot::TopLeft,
            Pivot::TopCenter,
            Pivot::TopRight,
            Pivot::CenterLeft,
            Pivot::Center,
            Pivot::CenterRight,
            Pivot::BottomLeft,
            Pivot::BottomCenter,
            Pivot::BottomRight,
        ]
    }

    /// Display label for UI.
    pub fn label(&self) -> &'static str {
        match self {
            Pivot::TopLeft => "Top Left",
            Pivot::TopCenter => "Top Center",
            Pivot::TopRight => "Top Right",
            Pivot::CenterLeft => "Center Left",
            Pivot::Center => "Center",
            Pivot::CenterRight => "Center Right",
            Pivot::BottomLeft => "Bottom Left",
            Pivot::BottomCenter => "Bottom Center",
            Pivot::BottomRight => "Bottom Right",
        }
    }
}

impl std::fmt::Display for Pivot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Calculates the top-left corner position for a rectangle
/// given an entity position, the rectangle's size, and a pivot point.
#[inline]
pub fn pivot_offset(entity_pos: Vec2, size: Vec2, pivot: Pivot) -> Vec2 {
    let offset = pivot.as_normalized();
    Vec2::new(
        entity_pos.x - size.x * offset.x,
        entity_pos.y - size.y * offset.y,
    )
}

/// Update the position of an entity and any children it may have.
pub fn update_entity_position(ecs: &mut Ecs, entity: Entity, new_pos: Vec2) {
    let old_pos = if let Some(pos) = ecs.get_store_mut::<Transform>().get_mut(entity) {
        let old = pos.position;
        pos.position = new_pos;
        old
    } else {
        return;
    };

    let delta = new_pos - old_pos;
    if delta == Vec2::ZERO {
        return;
    }

    for child in get_children(ecs, entity) {
        let child_new_pos = if let Some(child_pos) = ecs.get_store_mut::<Transform>().get_mut(child)
        {
            let new = child_pos.position + delta;
            child_pos.position = new;
            new
        } else {
            return;
        };

        update_entity_position(ecs, child, child_new_pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_ron_round_trip_preserves_z() {
        let ron = ron::to_string(&Transform {
            visible: true,
            position: Vec2::new(12.0, 34.0),
            pivot: Pivot::BottomCenter,
            z: 7,
        })
        .unwrap();

        let restored: Transform = ron::from_str(&ron).unwrap();

        assert_eq!(Transform::default().z, 0);
        assert_eq!(restored.z, 7);
    }
}
