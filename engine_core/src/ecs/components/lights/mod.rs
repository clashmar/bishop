use bishop::prelude::Vec2;

#[cfg(test)]
mod tests;

pub mod area_light;
pub mod glow;
pub mod light_settings;
pub mod point_light;
pub mod shadow_settings;
pub mod spot_light;

pub use area_light::*;
pub use glow::*;
pub use light_settings::*;
pub use point_light::*;
pub use shadow_settings::*;
pub use spot_light::*;

/// Normalizes a finite, non-zero light direction.
pub(crate) fn normalized_direction(direction: Vec2) -> Option<Vec2> {
    let length_squared = direction.length_squared();
    if !direction.x.is_finite()
        || !direction.y.is_finite()
        || !length_squared.is_finite()
        || length_squared <= 0.0
    {
        None
    } else {
        Some(direction / length_squared.sqrt())
    }
}
