use bishop::prelude::{Rect, Vec2};
use crate::assets::SpriteManager;
use crate::ecs::{
    CurrentFrame, Ecs, Entity, Occluder, OccluderSource, Pivot, LightingLayerScope, Shape2D,
    Sprite, SpriteId, TilePlacement,
};
use crate::rendering::helpers::{pivot_adjusted_position, resolve_visual_entity};
use crate::tiles::TileRegistry;
use crate::worlds::RoomLayer;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CollectedOccluder {
    pub(crate) entity: Entity,
    pub(crate) owner_layer: RoomLayer,
    pub(crate) scope: LightingLayerScope,
    pub(crate) occlusion: f32,
    pub(crate) self_shadow: bool,
    pub(crate) source: OccluderRenderSource,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OccluderRenderSource {
    Alpha {
        sprite_id: SpriteId,
        source_rect: Rect,
        destination: Rect,
        flip_x: bool,
    },
    Geometry {
        shape: Shape2D,
        top_left: Vec2,
    },
    TileCell {
        bounds: Rect,
    },
}

impl OccluderRenderSource {
    pub(crate) fn world_bounds(&self) -> Option<Rect> {
        let bounds = match self {
            Self::Alpha { destination, .. } | Self::TileCell { bounds: destination } => *destination,
            Self::Geometry { shape, top_left } => {
                let (width, height) = shape.size();
                Rect::new(top_left.x, top_left.y, width, height)
            }
        };
        (rect_is_finite(bounds) && bounds.w > 0.0 && bounds.h > 0.0).then_some(bounds)
    }
}

pub(crate) fn collect_occluder(
    ecs: &Ecs,
    sprite_manager: &SpriteManager,
    entity: Entity,
    owner_layer: RoomLayer,
    position: Vec2,
    pivot: Pivot,
    grid_size: f32,
    tile_registry: &TileRegistry,
) -> Option<CollectedOccluder> {
    let placement = ecs.get_store::<TilePlacement>().get(entity);
    if let Some(placement) = placement {
        let definition = tile_registry.get(placement.definition)?;
        if !definition
            .components
            .iter()
            .any(|snapshot| snapshot.type_name == Occluder::TYPE_NAME)
        {
            return None;
        }
    }
    let occluder = *ecs.get_store::<Occluder>().get(entity)?;
    if occluder.validate().is_err() {
        return None;
    }

    let source = match (placement, occluder.source) {
        (Some(_), OccluderSource::TileCell) => {
            let top_left = position;
            if !top_left.is_finite() || !grid_size.is_finite() || grid_size <= 0.0 {
                return None;
            }
            let bounds = Rect::new(top_left.x, top_left.y, grid_size, grid_size);
            if !rect_is_finite(bounds) {
                return None;
            }
            OccluderRenderSource::TileCell { bounds }
        }
        (None, OccluderSource::DisplayedVisualAlpha) => {
            let source = resolve_alpha_source(ecs, sprite_manager, entity, position, pivot)?;
            OccluderRenderSource::Alpha {
                sprite_id: source.sprite_id,
                source_rect: source.source_rect,
                destination: source.destination,
                flip_x: source.flip_x,
            }
        }
        (None, OccluderSource::Geometry { shape, offset }) => {
            let size = shape.size();
            let dimensions = Vec2::new(size.0, size.1);
            let top_left = pivot_adjusted_position(position + offset, dimensions, pivot);
            let bounds = Rect::new(top_left.x, top_left.y, dimensions.x, dimensions.y);
            if !rect_is_finite(bounds) {
                return None;
            }
            OccluderRenderSource::Geometry { shape, top_left }
        }
        // Tile-cell semantics are reserved for placements; placements always cover the cell
        (Some(_), _) | (None, OccluderSource::TileCell) => return None,
    };

    Some(CollectedOccluder {
        entity,
        owner_layer,
        scope: occluder.layer_scope,
        occlusion: occluder.occlusion,
        self_shadow: occluder.self_shadow,
        source,
    })
}

fn resolve_alpha_source(
    ecs: &Ecs,
    sprite_manager: &SpriteManager,
    entity: Entity,
    position: Vec2,
    pivot: Pivot,
) -> Option<AlphaVisual> {
    let visual_entity = resolve_visual_entity(ecs, entity);
    if let Some(frame) = ecs.get_store::<CurrentFrame>().get(visual_entity)
        && frame.has_valid_asset()
        && (sprite_manager.contains(frame.sprite_id)
            || sprite_manager.path_for_id(frame.sprite_id).is_some())
        && frame.frame_size.is_finite()
        && frame.frame_size.x > 0.0
        && frame.frame_size.y > 0.0
        && frame.offset.is_finite()
    {
        let frame_position = pivot_adjusted_position(position, frame.frame_size, pivot) + frame.offset;
        let source_rect = Rect::new(
            frame.col as f32 * frame.frame_size.x,
            frame.row as f32 * frame.frame_size.y,
            frame.frame_size.x,
            frame.frame_size.y,
        );
        let destination = Rect::new(
            frame_position.x,
            frame_position.y,
            frame.frame_size.x,
            frame.frame_size.y,
        );
        if rect_is_finite(source_rect) && rect_is_finite(destination) {
            return Some(AlphaVisual {
                sprite_id: frame.sprite_id,
                source_rect,
                destination,
                flip_x: frame.flip_x,
            });
        }
    }

    let sprite = ecs.get_store::<Sprite>().get(visual_entity)?;
    if !sprite.has_valid_asset() {
        return None;
    }
    let (width, height) = sprite_manager.texture_size(sprite.sprite)?;
    let size = Vec2::new(width, height);
    if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let draw_position = pivot_adjusted_position(position, size, pivot);
    let source_rect = Rect::new(0.0, 0.0, size.x, size.y);
    let destination = Rect::new(draw_position.x, draw_position.y, size.x, size.y);
    if !rect_is_finite(source_rect) || !rect_is_finite(destination) {
        return None;
    }

    Some(AlphaVisual {
        sprite_id: sprite.sprite,
        source_rect,
        destination,
        flip_x: false,
    })
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.x.is_finite()
        && rect.y.is_finite()
        && rect.w.is_finite()
        && rect.h.is_finite()
        && (rect.x + rect.w).is_finite()
        && (rect.y + rect.h).is_finite()
}

struct AlphaVisual {
    sprite_id: SpriteId,
    source_rect: Rect,
    destination: Rect,
    flip_x: bool,
}

/// Returns whether the displayed alpha sample fully blocks light.
#[cfg(test)]
pub(crate) fn alpha_blocks(alpha: f32) -> bool {
    alpha.is_finite() && alpha >= 0.5
}
