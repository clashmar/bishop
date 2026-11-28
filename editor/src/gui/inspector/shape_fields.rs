use engine_core::ecs::{Shape2D, ShapeDimensionField};

/// Applies editor input to each dimension exposed by a primitive shape.
pub fn edit_shape_dimensions(
    shape: &mut Shape2D,
    mut edit: impl FnMut(usize, ShapeDimensionField) -> f32,
) -> usize {
    let fields = shape.dimension_fields();
    let mut edited_fields = 0;

    for (index, field) in fields.into_iter().enumerate() {
        let Some(field) = field else {
            continue;
        };
        shape.set_dimension(field.dimension, edit(index, field));
        edited_fields += 1;
    }

    edited_fields
}

#[cfg(test)]
mod tests {
    use super::edit_shape_dimensions;
    use engine_core::ecs::Shape2D;

    #[test]
    fn edit_shape_dimensions_updates_the_shared_fields_in_order() {
        let mut shape = Shape2D::Aabb {
            width: 8.0,
            height: 12.0,
        };

        let edited = edit_shape_dimensions(&mut shape, |index, field| {
            assert_eq!(field.label, ["Width:", "Height:"][index]);
            field.value + 1.0
        });

        assert_eq!(edited, 2);
        assert_eq!(
            shape,
            Shape2D::Aabb {
                width: 9.0,
                height: 13.0,
            },
        );
    }

    #[test]
    fn edit_shape_dimensions_does_not_expose_point_dimensions() {
        let mut shape = Shape2D::Point;
        let edited = edit_shape_dimensions(&mut shape, |_, _| unreachable!());

        assert_eq!(edited, 0);
        assert_eq!(shape, Shape2D::Point);
    }
}
