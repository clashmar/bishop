use crate::ecs::components::point_light::PointLightLayerScope;
use crate::ecs::components::shape::Shape2D;
use bishop::types::Vec2;
use ecs_component::ecs_component;
use serde::{Deserialize, Serialize};
use serde_with::serde_as;

/// Entity component that opts into blocking direct point light.
#[ecs_component]
#[serde_as]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Occluder {
    /// Selects the displayed visual alpha mask or independent geometry.
    pub source: OccluderSource,
    /// Selects the layers whose point-light contributions this blocks.
    pub layer_scope: PointLightLayerScope,
}

impl Default for Occluder {
    fn default() -> Self {
        Self {
            source: OccluderSource::default(),
            layer_scope: PointLightLayerScope::default(),
        }
    }
}

impl Occluder {
    /// Validates geometry before it is collected for rendering.
    pub fn validate(&self) -> Result<(), OccluderValidationError> {
        let OccluderSource::Geometry { shape, offset } = self.source else {
            return Ok(());
        };

        if !offset.x.is_finite() || !offset.y.is_finite() {
            return Err(OccluderValidationError::NonFiniteOffset);
        }

        if shape.has_positive_finite_dimensions() {
            Ok(())
        } else {
            Err(OccluderValidationError::InvalidDimensions)
        }
    }
}

/// Identifies an invalid authored occluder geometry field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OccluderValidationError {
    /// Geometry offsets must contain only finite values.
    NonFiniteOffset,
    /// Geometry dimensions must be finite and strictly positive.
    InvalidDimensions,
}

impl std::fmt::Display for OccluderValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::NonFiniteOffset => "Occluder offsets must be finite",
            Self::InvalidDimensions => "Occluder dimensions must be finite and positive",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for OccluderValidationError {}

/// Selects the light-blocking silhouette used by an occluder.
#[serde_as]
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OccluderSource {
    /// Use the currently displayed visual's alpha as the silhouette.
    #[default]
    DisplayedVisualAlpha,
    /// Use geometry independent of the entity's physics collider.
    Geometry {
        /// Selects one primitive silhouette independent of physics colliders.
        shape: Shape2D,
        /// Offsets the primitive from its entity position.
        #[serde_as(as = "serde_with::FromInto<[f32; 2]>")]
        offset: Vec2,
    },
    /// Blocks the complete grid cell of a tile placement.
    TileCell,
}

impl std::fmt::Display for OccluderSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DisplayedVisualAlpha => formatter.write_str("Displayed Visual Alpha"),
            Self::Geometry { .. } => formatter.write_str("Geometry"),
            Self::TileCell => formatter.write_str("Tile Cell"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Occluder, OccluderSource};
    use crate::ecs::components::shape::Shape2D;
    use crate::ecs::component_registry::COMPONENTS;
    use crate::ecs::{comp_type_name, PointLightLayerScope};
    use bishop::prelude::vec2;

    #[test]
    fn occluder_when_default_then_uses_displayed_visual_alpha_and_owning_layer() {
        let occluder = Occluder::default();

        assert_eq!(occluder.source, OccluderSource::DisplayedVisualAlpha);
        assert_eq!(occluder.layer_scope, PointLightLayerScope::OwningLayer);
    }

    #[test]
    fn occluder_when_round_tripped_then_preserves_geometry_and_layer_scope() {
        let occluder = Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Capsule {
                    radius: 3.5,
                    height: 9.0,
                },
                offset: vec2(-2.0, 4.0),
            },
            layer_scope: PointLightLayerScope::AllVisibleLayers,
        };

        let serialized = ron::to_string(&occluder).unwrap();
        let restored: Occluder = ron::from_str(&serialized).unwrap();

        assert_eq!(restored, occluder);
    }

    #[test]
    fn occluder_when_round_tripped_then_preserves_tile_cell_source_and_layer_scope() {
        let occluder = Occluder {
            source: OccluderSource::TileCell,
            layer_scope: PointLightLayerScope::AllVisibleLayers,
        };

        let Ok(serialized) = ron::to_string(&occluder) else {
            panic!("tile-cell occluder should serialize");
        };
        let Ok(restored) = ron::from_str::<Occluder>(&serialized) else {
            panic!("tile-cell occluder should deserialize");
        };

        assert_eq!(restored, occluder);
    }

    #[test]
    fn occluder_when_geometry_is_invalid_then_rejects_non_positive_dimensions_and_non_finite_values() {
        let invalid_shapes = [
            Shape2D::Aabb {
                width: 0.0,
                height: 2.0,
            },
            Shape2D::Aabb {
                width: 2.0,
                height: -1.0,
            },
            Shape2D::Circle { radius: -1.0 },
            Shape2D::Capsule {
                radius: 2.0,
                height: 0.0,
            },
            Shape2D::Capsule {
                radius: f32::INFINITY,
                height: 2.0,
            },
            Shape2D::Point,
        ];

        for shape in invalid_shapes {
            let occluder = Occluder {
                source: OccluderSource::Geometry {
                    shape,
                    offset: vec2(0.0, 0.0),
                },
                ..Default::default()
            };

            assert!(occluder.validate().is_err(), "expected {shape:?} to be rejected");
        }

        let non_finite_offset = Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 2.0,
                    height: 2.0,
                },
                offset: vec2(f32::NAN, 0.0),
            },
            ..Default::default()
        };
        assert!(non_finite_offset.validate().is_err());
    }

    #[test]
    fn occluder_when_registered_then_component_registry_contains_it() {
        assert!(COMPONENTS
            .iter()
            .any(|component| component.type_name == comp_type_name::<Occluder>()));
    }
}
