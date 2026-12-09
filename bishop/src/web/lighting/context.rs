use super::super::gl_context::WebContext;
use super::super::target::WebRenderTarget;
use super::WebLightingRenderer;
use crate::material::{AmbientPassParams, LightPassParams, LightVisibilityParams};

impl WebContext {
    pub(crate) fn apply_ambient_pass(
        &mut self,
        source: &WebRenderTarget,
        destination: &WebRenderTarget,
        params: AmbientPassParams,
    ) -> Result<(), String> {
        if self.renderer.active_target.is_some() {
            return Err("WebGL2 lighting pass cannot run inside an active target".to_owned());
        }
        self.lighting_renderer.ambient(source, destination, params)
    }

    pub(crate) fn apply_light_visibility_mask(
        &mut self,
        occluders: &WebRenderTarget,
        previous_visibility: &WebRenderTarget,
        destination: &WebRenderTarget,
        params: LightVisibilityParams,
    ) -> Result<(), String> {
        if self.renderer.active_target.is_some() {
            return Err("WebGL2 lighting pass cannot run inside an active target".to_owned());
        }
        self.lighting_renderer.visibility_mask(
            occluders,
            previous_visibility,
            destination,
            params,
        )
    }

    pub(crate) fn apply_light_pass(
        &mut self,
        source: &WebRenderTarget,
        destination: &WebRenderTarget,
        visibility_mask: Option<&WebRenderTarget>,
        params: LightPassParams,
    ) -> Result<(), String> {
        if self.renderer.active_target.is_some() {
            return Err("WebGL2 lighting pass cannot run inside an active target".to_owned());
        }
        self.lighting_renderer.direct(
            source,
            destination,
            visibility_mask,
            params,
        )
    }

    pub(crate) fn apply_composite_lighting_pass(
        &mut self,
        albedo: &WebRenderTarget,
        illumination: &WebRenderTarget,
        destination: &WebRenderTarget,
    ) -> Result<(), String> {
        if self.renderer.active_target.is_some() {
            return Err("WebGL2 lighting pass cannot run inside an active target".to_owned());
        }
        self.lighting_renderer.composite(albedo, illumination, destination)
    }
}
