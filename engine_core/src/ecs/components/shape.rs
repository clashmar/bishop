use serde::{Deserialize, Serialize};
use std::fmt;
use strum_macros::EnumIter;

/// Default width and height for a newly created primitive shape.
pub const DEFAULT_SHAPE_DIMENSION: f32 = 16.0;

/// A primitive two-dimensional shape shared by physics and light occlusion.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, EnumIter)]
pub enum Shape2D {
    /// Axis-aligned bounding box.
    Aabb { width: f32, height: f32 },
    /// Circle centered on the shape position.
    Circle { radius: f32 },
    /// Vertical capsule: two half-circles connected by a rectangle.
    Capsule { radius: f32, height: f32 },
    /// Single point (zero-area shape).
    Point,
}

/// A dimension editable for one primitive shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeDimension {
    Width,
    Height,
    Radius,
    CapsuleHeight,
}

/// One labeled dimension value exposed by a primitive shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeDimensionField {
    pub dimension: ShapeDimension,
    pub label: &'static str,
    pub value: f32,
}

impl Shape2D {
    /// Returns the editor label for this shape.
    pub fn ui_label(self) -> &'static str {
        match self {
            Self::Aabb { .. } => "AABB",
            Self::Circle { .. } => "Circle",
            Self::Capsule { .. } => "Capsule",
            Self::Point => "Point",
        }
    }

    /// Returns editable dimensions in their inspector order.
    pub fn dimension_fields(self) -> [Option<ShapeDimensionField>; 2] {
        match self {
            Self::Aabb { width, height } => [
                Some(ShapeDimensionField {
                    dimension: ShapeDimension::Width,
                    label: "Width:",
                    value: width,
                }),
                Some(ShapeDimensionField {
                    dimension: ShapeDimension::Height,
                    label: "Height:",
                    value: height,
                }),
            ],
            Self::Circle { radius } => [
                Some(ShapeDimensionField {
                    dimension: ShapeDimension::Radius,
                    label: "Radius:",
                    value: radius,
                }),
                None,
            ],
            Self::Capsule { radius, height } => [
                Some(ShapeDimensionField {
                    dimension: ShapeDimension::Radius,
                    label: "Radius:",
                    value: radius,
                }),
                Some(ShapeDimensionField {
                    dimension: ShapeDimension::CapsuleHeight,
                    label: "Height:",
                    value: height,
                }),
            ],
            Self::Point => [None, None],
        }
    }

    /// Updates one of this shape's editable dimensions.
    pub fn set_dimension(&mut self, dimension: ShapeDimension, value: f32) -> bool {
        match (self, dimension) {
            (Self::Aabb { width, .. }, ShapeDimension::Width) => *width = value,
            (Self::Aabb { height, .. }, ShapeDimension::Height) => *height = value,
            (Self::Circle { radius }, ShapeDimension::Radius)
            | (Self::Capsule { radius, .. }, ShapeDimension::Radius) => *radius = value,
            (Self::Capsule { height, .. }, ShapeDimension::CapsuleHeight) => *height = value,
            _ => return false,
        }
        true
    }

    /// Returns whether every dimension is finite and strictly positive.
    pub fn has_positive_finite_dimensions(self) -> bool {
        match self {
            Self::Aabb { width, height } => {
                is_positive_finite(width) && is_positive_finite(height)
            }
            Self::Circle { radius } => is_positive_finite(radius),
            Self::Capsule { radius, height } => {
                is_positive_finite(radius) && is_positive_finite(height)
            }
            Self::Point => false,
        }
    }

    /// Returns this shape converted to the selected variant.
    pub fn convert_to(self, selected: Self) -> Self {
        match selected {
            Self::Aabb { .. } => match self {
                Self::Aabb { .. } => self,
                Self::Circle { radius } => Self::Aabb {
                    width: radius * 2.0,
                    height: radius * 2.0,
                },
                Self::Capsule { radius, height } => Self::Aabb {
                    width: radius * 2.0,
                    height: height + radius * 2.0,
                },
                Self::Point => Self::default(),
            },
            Self::Circle { .. } => match self {
                Self::Aabb { width, height } => Self::Circle {
                    radius: width.min(height) / 2.0,
                },
                Self::Circle { .. } => self,
                Self::Capsule { radius, .. } => Self::Circle { radius },
                Self::Point => Self::Circle {
                    radius: DEFAULT_SHAPE_DIMENSION / 2.0,
                },
            },
            Self::Capsule { .. } => match self {
                Self::Aabb { width, height } => {
                    let radius = width.min(height) / 2.0;
                    Self::Capsule {
                        radius,
                        height: height - radius * 2.0,
                    }
                }
                Self::Circle { radius } => Self::Capsule {
                    radius,
                    height: radius * 2.0,
                },
                Self::Capsule { .. } => self,
                Self::Point => Self::Capsule {
                    radius: DEFAULT_SHAPE_DIMENSION / 4.0,
                    height: DEFAULT_SHAPE_DIMENSION,
                },
            },
            Self::Point => Self::Point,
        }
    }

    /// Returns true if this shape has zero dimensions.
    pub fn is_default_size(self) -> bool {
        match self {
            Self::Aabb { width, height } => width == 0.0 && height == 0.0,
            Self::Circle { radius } => radius == 0.0,
            Self::Capsule { radius, height } => radius == 0.0 && height == 0.0,
            Self::Point => false,
        }
    }

    /// Returns the bounding-box size of this shape.
    pub fn size(self) -> (f32, f32) {
        match self {
            Self::Aabb { width, height } => (width, height),
            Self::Circle { radius } => {
                let diameter = radius * 2.0;
                (diameter, diameter)
            }
            Self::Capsule { radius, height } => (radius * 2.0, height + radius * 2.0),
            Self::Point => (0.0, 0.0),
        }
    }
}

impl Default for Shape2D {
    fn default() -> Self {
        Self::Aabb {
            width: DEFAULT_SHAPE_DIMENSION,
            height: DEFAULT_SHAPE_DIMENSION,
        }
    }
}

impl fmt::Display for Shape2D {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.ui_label())
    }
}

fn is_positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_SHAPE_DIMENSION, Shape2D, ShapeDimension};

    #[test]
    fn shape_2d_serialization_roundtrip_preserves_every_primitive() {
        let shapes = [
            Shape2D::Aabb {
                width: 8.0,
                height: 12.0,
            },
            Shape2D::Circle { radius: 5.0 },
            Shape2D::Capsule {
                radius: 3.0,
                height: 10.0,
            },
            Shape2D::Point,
        ];

        for shape in shapes {
            let serialized = ron::ser::to_string(&shape).unwrap();
            let restored: Shape2D = ron::de::from_str(&serialized).unwrap();
            assert_eq!(restored, shape);
        }
    }

    #[test]
    fn shape_2d_conversion_preserves_approximate_bounds() {
        assert_eq!(
            Shape2D::Aabb {
                width: 10.0,
                height: 24.0,
            }
            .convert_to(Shape2D::Capsule {
                radius: 0.0,
                height: 0.0,
            }),
            Shape2D::Capsule {
                radius: 5.0,
                height: 14.0,
            },
        );
        assert_eq!(
            Shape2D::Circle { radius: 5.0 }.convert_to(Shape2D::Capsule {
                radius: 0.0,
                height: 0.0,
            }),
            Shape2D::Capsule {
                radius: 5.0,
                height: 10.0,
            },
        );
    }

    #[test]
    fn shape_2d_conversion_from_point_uses_shared_default_dimensions() {
        assert_eq!(
            Shape2D::Point.convert_to(Shape2D::Aabb {
                width: 0.0,
                height: 0.0,
            }),
            Shape2D::default(),
        );
        assert_eq!(
            Shape2D::Point.convert_to(Shape2D::Circle { radius: 0.0 }),
            Shape2D::Circle {
                radius: DEFAULT_SHAPE_DIMENSION / 2.0,
            },
        );
    }

    #[test]
    fn shape_2d_dimension_fields_can_be_updated_by_both_inspectors() {
        let mut shape = Shape2D::Capsule {
            radius: 2.0,
            height: 7.0,
        };
        let fields = shape.dimension_fields();
        assert_eq!(fields[0].map(|field| field.label), Some("Radius:"));
        assert_eq!(fields[1].map(|field| field.label), Some("Height:"));
        assert!(shape.set_dimension(ShapeDimension::Radius, 4.0));
        assert!(shape.set_dimension(ShapeDimension::CapsuleHeight, 11.0));
        assert_eq!(
            shape,
            Shape2D::Capsule {
                radius: 4.0,
                height: 11.0,
            },
        );
    }

    #[test]
    fn shape_2d_positive_finite_dimensions_exclude_points_and_invalid_values() {
        assert!(!Shape2D::Point.has_positive_finite_dimensions());
        assert!(!Shape2D::Circle { radius: f32::INFINITY }.has_positive_finite_dimensions());
        assert!(Shape2D::Circle { radius: 1.0 }.has_positive_finite_dimensions());
    }
}
