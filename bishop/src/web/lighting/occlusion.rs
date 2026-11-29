use std::rc::Rc;

use glow::HasContext;

use super::super::gl_context::GlContext;
use super::{link_program, WebLightingRenderer, VERTEX_SHADER};
use crate::material::PointLightPassParams;
use crate::web::target::WebRenderTarget;

const FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
uniform sampler2D u_scene;
uniform vec2 u_resolution;
uniform vec2 u_center;
uniform float u_radius;
out vec4 out_color;
vec2 screen_to_uv(vec2 position) {
    return vec2(position.x / u_resolution.x, 1.0 - position.y / u_resolution.y);
}
void main() {
    vec2 sample_position = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    vec2 ray = sample_position - u_center;
    float distance_to_light = length(ray);
    if (distance_to_light <= 1.0 || distance_to_light >= u_radius) {
        out_color = vec4(1.0);
        return;
    }
    if (texture(u_scene, screen_to_uv(sample_position)).a >= 0.5) {
        out_color = vec4(1.0);
        return;
    }

    float step_count = ceil(distance_to_light);
    for (float step_index = 1.0; step_index < step_count; step_index += 1.0) {
        vec2 ray_position = u_center + ray * (step_index / step_count);
        if (texture(u_scene, screen_to_uv(ray_position)).a >= 0.5) {
            out_color = vec4(0.0);
            return;
        }
    }

    out_color = vec4(1.0);
}
";

pub(super) struct OcclusionMaskRenderer {
    owner: Rc<GlContext>,
    program: glow::Program,
    scene: glow::UniformLocation,
    resolution: glow::UniformLocation,
    center: glow::UniformLocation,
    radius: glow::UniformLocation,
}

impl OcclusionMaskRenderer {
    pub(super) fn new(owner: Rc<GlContext>) -> Result<Self, String> {
        owner.make_current()?;
        let program = unsafe { link_program(&owner.gl, VERTEX_SHADER, FRAGMENT_SHADER)? };
        let gl = &owner.gl;
        let locations = unsafe {
            (
                gl.get_uniform_location(program, "u_scene"),
                gl.get_uniform_location(program, "u_resolution"),
                gl.get_uniform_location(program, "u_center"),
                gl.get_uniform_location(program, "u_radius"),
            )
        };
        let (Some(scene), Some(resolution), Some(center), Some(radius)) = locations else {
            unsafe { gl.delete_program(program) };
            return Err("WebGL2 occlusion shader is missing required uniforms".to_owned());
        };
        Ok(Self { owner, program, scene, resolution, center, radius })
    }

    pub(super) fn render(
        &self,
        renderer: &WebLightingRenderer,
        occluders: &WebRenderTarget,
        destination: &WebRenderTarget,
        params: PointLightPassParams,
    ) -> Result<(), String> {
        renderer.draw_custom_pass(
            occluders,
            None,
            destination,
            self.program,
            "point-light visibility mask",
            &self.scene,
            None,
            |gl, width, height| unsafe {
                gl.uniform_2_f32(Some(&self.resolution), width as f32, height as f32);
                gl.uniform_2_f32(Some(&self.center), params.center[0], params.center[1]);
                gl.uniform_1_f32(Some(&self.radius), params.radius.max(0.0));
            },
        )
    }
}

impl Drop for OcclusionMaskRenderer {
    fn drop(&mut self) {
        if self.owner.make_current().is_ok() {
            unsafe { self.owner.gl.delete_program(self.program) };
        }
    }
}
