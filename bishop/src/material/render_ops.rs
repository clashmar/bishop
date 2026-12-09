//! Render operations trait for offscreen render targets.

/// Minimum amount of per-light shadow attenuation.
pub const SHADOW_STRENGTH_MIN: f32 = 0.0;
/// Maximum amount of per-light shadow attenuation.
pub const SHADOW_STRENGTH_MAX: f32 = 1.0;


use super::BishopRenderTarget;
use crate::types::Rect;

/// Room-wide ambient values consumed by the fixed ambient pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbientPassParams {
    /// Linear RGB multiplier before darkness and exposure are applied.
    pub color: [f32; 3],
    /// Ambient exposure multiplier.
    pub exposure: f32,
    /// Room darkness in the inclusive range 0..=1.
    pub darkness: f32,
}

/// Screen-space geometry for one direct light and its visibility mask.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightPassGeometry {
    /// Radial point source.
    Point {
        /// Light center in destination render-target pixel coordinates.
        center: [f32; 2],
        /// Light radius in destination render-target pixels.
        radius: f32,
        /// Radial falloff exponent.
        attenuation: f32,
    },
    /// Cone-shaped spotlight.
    Spot {
        /// Light origin in destination render-target pixel coordinates.
        origin: [f32; 2],
        /// Normalized light-travel direction in screen coordinates.
        direction: [f32; 2],
        /// Light range in destination render-target pixels.
        range: f32,
        /// Radial falloff exponent.
        attenuation: f32,
        /// Full inner-cone angle in radians.
        inner_angle_radians: f32,
        /// Full outer-cone angle in radians.
        outer_angle_radians: f32,
    },
    /// Parallel directional light spanning the full render target.
    Directional {
        /// Normalized light-travel direction in screen coordinates.
        direction: [f32; 2],
    },
    /// Rectangular emitter with an area-shaped footprint and sampled visibility.
    Area {
        /// Emitter center in destination render-target pixel coordinates.
        center: [f32; 2],
        /// Emitter width in destination render-target pixels.
        width: f32,
        /// Emitter height in destination render-target pixels.
        height: f32,
        /// Emitter rotation in screen-space radians.
        rotation_radians: f32,
        /// Light range in destination render-target pixels.
        range: f32,
        /// Radial falloff exponent.
        attenuation: f32,
    },
}

/// Common radiance and sampling settings for one direct-light pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightPassParams {
    /// Source geometry in destination render-target pixels.
    pub geometry: LightPassGeometry,
    /// Linear RGB light color.
    pub color: [f32; 3],
    /// Light intensity multiplier.
    pub intensity: f32,
    /// Quantize light falloff sampling to a pixel grid when enabled.
    pub pixelated: bool,
    /// Light-sampling grid spacing in destination render-target pixels.
    pub pixel_size: f32,
    /// World-origin position in destination render-target pixel coordinates.
    pub pixel_grid_origin: [f32; 2],
    /// Visibility-filter radius in destination render-target pixels; zero keeps shadows hard.
    pub shadow_softness: f32,
    /// Fraction of shadow attenuation applied, clamped to the inclusive range 0..=1.
    pub shadow_strength: f32,
}

/// Geometry and filtering controls for one occluder visibility-mask pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightVisibilityParams {
    /// Screen-space source geometry.
    pub geometry: LightPassGeometry,
    /// Screen-space blocker bounds; `None` means it cannot block visibility.
    pub occluder_bounds: Option<Rect>,
    /// Extra culling margin for snapped pixel-grid samples.
    pub pixel_grid_cull_padding: f32,
    /// Fraction of available shadow reach used to fade the blocker.
    pub shadow_fade_strength: f32,
    /// Occlusion opacity applied by the current blocker.
    pub occlusion: f32,
    /// Enables depth-weighted self-shadowing for this visual-alpha receiver.
    pub self_shadow_receiver: bool,
}

/// One sprite-emission input for the fixed emission pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmissionPassParams {
    /// Linear RGB emission color.
    pub color: [f32; 3],
    /// Emission intensity multiplier.
    pub intensity: f32,
    /// Halo sampling spread in destination render-target pixels.
    pub halo_spread: f32,
    /// Quantize emission-mask and halo sampling to a pixel grid when enabled.
    pub pixelated: bool,
    /// Pixel-grid spacing in destination render-target pixels.
    pub pixel_size: f32,
    /// World-origin position in destination render-target pixel coordinates.
    pub pixel_grid_origin: [f32; 2],
}

/// Returns whether a pass uses separate source-mask, illumination, and output handles.
pub fn emission_pass_targets_are_distinct<T>(
    source_mask: &T,
    illumination: &T,
    destination: &T,
) -> bool {
    !std::ptr::eq(source_mask, illumination)
        && !std::ptr::eq(source_mask, destination)
        && !std::ptr::eq(illumination, destination)
}

/// Returns whether a point-light pass uses distinct source, destination, and optional mask targets.
pub fn light_pass_targets_are_distinct<T>(
    visibility_mask: Option<&T>,
    source: &T,
    destination: &T,
) -> bool {
    !std::ptr::eq(source, destination)
        && visibility_mask.is_none_or(|mask| {
            !std::ptr::eq(mask, source) && !std::ptr::eq(mask, destination)
        })
}

/// Trait for render target operations (offscreen rendering and drawing).
pub trait RenderOps {
    /// Redirects rendering to an offscreen render target.
    fn begin_render_to_target(&mut self, rt: &BishopRenderTarget);

    /// Stops rendering to the offscreen target and restores the screen surface.
    fn end_render_to_target(&mut self);

    /// Draws a render target's contents as a textured quad at the given position and size.
    fn draw_render_target(&mut self, rt: &BishopRenderTarget, x: f32, y: f32, w: f32, h: f32);

    /// Initializes encoded room ambient irradiance in a distinct destination target.
    fn apply_ambient_pass(
        &mut self,
        source: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        params: AmbientPassParams,
    ) -> Result<(), String>;

    /// Adds one sprite-shaped emission source and its halo to encoded illumination.
    fn apply_emission_pass(
        &mut self,
        source_mask: &BishopRenderTarget,
        illumination: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        params: EmissionPassParams,
    ) -> Result<(), String>;

    /// Generates a light visibility mask from one occluder's coverage and controls.
    fn apply_light_visibility_mask(
        &mut self,
        occluders: &BishopRenderTarget,
        previous_visibility: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        params: LightVisibilityParams,
    ) -> Result<(), String>;

    /// Adds one direct light to a previously encoded illumination target.
    fn apply_light_pass(
        &mut self,
        source: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        visibility_mask: Option<&BishopRenderTarget>,
        params: LightPassParams,
    ) -> Result<(), String>;

    /// Combines raw albedo with encoded illumination and tone-maps into a distinct destination.
    fn composite_lighting_pass(
        &mut self,
        albedo: &BishopRenderTarget,
        illumination: &BishopRenderTarget,
        destination: &BishopRenderTarget,
    ) -> Result<(), String>;

    /// Returns a creation or backend-ownership failure attached to a target.
    fn render_target_error(&self, rt: &BishopRenderTarget) -> Option<String>;

    /// Creates a render target compatible with the texture renderer for drawing via `draw_render_target`.
    fn create_drawable_render_target(&self, width: u32, height: u32) -> BishopRenderTarget;
}

#[cfg(test)]
mod tests {
    use super::light_pass_targets_are_distinct;

    #[test]
    fn light_pass_when_mask_is_absent_then_accepts_distinct_targets() {
        let source = 1;
        let destination = 2;

        assert!(light_pass_targets_are_distinct(
            None,
            &source,
            &destination,
        ));
        assert!(!light_pass_targets_are_distinct(
            None,
            &source,
            &source,
        ));
    }

    #[test]
    fn light_pass_when_mask_aliases_source_or_destination_then_rejects() {
        let source = 1;
        let destination = 2;
        let distinct_mask = 3;

        assert!(light_pass_targets_are_distinct(
            Some(&distinct_mask),
            &source,
            &destination,
        ));
        assert!(!light_pass_targets_are_distinct(
            Some(&source),
            &source,
            &destination,
        ));
        assert!(!light_pass_targets_are_distinct(
            Some(&destination),
            &source,
            &destination,
        ));
    }
}
