use crate::ecs::components::lights::LightingLayerScope;
use crate::ecs::components::shape::Shape2D;
use crate::ecs::reflect_field::{FieldInfo, Reflect, ReflectField};
use bishop::types::Vec2;
use ecs_component::ecs_component;
use serde::{Deserialize, Serialize};
use serde_with::serde_as;

/// Entity component that opts into blocking direct light.
#[ecs_component]
#[serde_as]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Occluder {
    /// Selects the displayed visual alpha mask or independent geometry.
    pub source: OccluderSource,
    /// Selects the layers whose direct-light contributions this blocks.
    pub layer_scope: LightingLayerScope,
    /// Fraction of the direct light this occluder blocks (0 transmits all, 1 blocks all).
    pub occlusion: f32,
    /// Whether a displayed visual-alpha occluder may receive its own shadow.
    pub self_shadow: bool,
}

impl Default for Occluder {
    fn default() -> Self {
        Self {
            source: OccluderSource::default(),
            layer_scope: LightingLayerScope::default(),
            occlusion: Self::OCCLUSION_MAX,
            self_shadow: false,
        }
    }
}

impl Reflect for Occluder {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        vec![
            f32::field_info(&mut self.occlusion, "occlusion"),
            bool::field_info(&mut self.self_shadow, "self_shadow"),
        ]
    }
}

impl Occluder {
    /// Minimum occlusion amount.
    pub const OCCLUSION_MIN: f32 = 0.0;
    /// Maximum occlusion amount.
    pub const OCCLUSION_MAX: f32 = 1.0;

    /// Validates occlusion and geometry before collection for rendering.
    pub fn validate(&self) -> Result<(), OccluderValidationError> {
        if !self.occlusion.is_finite()
            || !(Self::OCCLUSION_MIN..=Self::OCCLUSION_MAX).contains(&self.occlusion)
        {
            return Err(OccluderValidationError::InvalidOcclusion);
        }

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
    /// Occlusion must be finite and in the inclusive range 0..=1.
    InvalidOcclusion,
    /// Geometry offsets must contain only finite values.
    NonFiniteOffset,
    /// Geometry dimensions must be finite and strictly positive.
    InvalidDimensions,
}

impl std::fmt::Display for OccluderValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidOcclusion => "Occluder occlusion must be finite and in 0..=1",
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
    use crate::ecs::reflect_field::Reflect;
    use crate::ecs::{comp_type_name, LightingLayerScope};
    use bishop::prelude::vec2;

    #[test]
    fn occluder_when_default_then_uses_displayed_visual_alpha_and_owning_layer() {
        let occluder = Occluder::default();

        assert_eq!(occluder.source, OccluderSource::DisplayedVisualAlpha);
        assert_eq!(occluder.layer_scope, LightingLayerScope::OwningLayer);
        assert_eq!(occluder.occlusion, Occluder::OCCLUSION_MAX);
        assert!(!occluder.self_shadow);
    }

    #[test]
    fn occluder_when_self_shadow_is_enabled_then_serializes_and_reflects_setting() {
        let occluder = Occluder {
            self_shadow: true,
            ..Occluder::default()
        };
        let serialized = ron::to_string(&occluder).unwrap();
        let mut restored: Occluder = ron::from_str(&serialized).unwrap();

        assert!(restored.self_shadow);
        let fields = restored.fields();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[1].name, "self_shadow");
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
            layer_scope: LightingLayerScope::AllVisibleLayers,
            occlusion: 0.35,
            self_shadow: false,
        };

        let serialized = ron::to_string(&occluder).unwrap();
        let mut restored: Occluder = ron::from_str(&serialized).unwrap();

        assert_eq!(restored, occluder);
        let fields = restored.fields();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].name, "occlusion");
        assert_eq!(fields[1].name, "self_shadow");
    }

    #[test]
    fn occluder_when_occlusion_is_omitted_then_defaults_to_fully_opaque() -> Result<(), ron::Error> {
        let occluder: Occluder = ron::from_str(
            "(source: displayed_visual_alpha, layer_scope: owning_layer)",
        )?;

        assert_eq!(occluder.occlusion, Occluder::OCCLUSION_MAX);
        assert!(!occluder.self_shadow);
        Ok(())
    }

    #[test]
    fn occluder_when_occlusion_is_valid_then_accepts_unit_interval() {
        for occlusion in [
            Occluder::OCCLUSION_MIN,
            0.5,
            Occluder::OCCLUSION_MAX,
        ] {
            let occluder = Occluder {
                occlusion,
                ..Occluder::default()
            };
            assert!(occluder.validate().is_ok());
        }
    }

    #[test]
    fn occluder_when_occlusion_is_invalid_then_rejects_non_finite_and_out_of_range_values() {
        use super::OccluderValidationError;

        for occlusion in [
            f32::NAN,
            f32::INFINITY,
            Occluder::OCCLUSION_MIN - 0.1,
            Occluder::OCCLUSION_MAX + 0.1,
        ] {
            let occluder = Occluder {
                occlusion,
                ..Occluder::default()
            };
            assert_eq!(
                occluder.validate(),
                Err(OccluderValidationError::InvalidOcclusion),
            );
        }
    }

    #[test]
    fn occluder_when_round_tripped_then_preserves_tile_cell_source_and_layer_scope() {
        let occluder = Occluder {
            source: OccluderSource::TileCell,
            layer_scope: LightingLayerScope::AllVisibleLayers,
            ..Occluder::default()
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
