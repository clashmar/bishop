use std::rc::Rc;

use glow::HasContext;

use super::super::gl_context::GlContext;
use super::{link_program, WebLightingRenderer, VERTEX_SHADER};
use crate::material::LightPassGeometry;
use crate::web::target::WebRenderTarget;

const FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
uniform sampler2D u_scene;
uniform vec2 u_resolution;
uniform vec4 u_source;
uniform vec4 u_shape;
out vec4 out_color;
vec2 screen_to_uv(vec2 position) {
    return vec2(position.x / u_resolution.x, 1.0 - position.y / u_resolution.y);
}
float occluder_alpha(vec2 position) {
    return texture(u_scene, screen_to_uv(position)).a;
}
float visible_to_source(vec2 sample_position, vec2 source_position, float max_distance) {
    vec2 ray = sample_position - source_position;
    float distance_to_light = length(ray);
    if (distance_to_light <= 1.0 || distance_to_light >= max_distance) {
        return 1.0;
    }
    if (occluder_alpha(sample_position) >= 0.5) {
        return 1.0;
    }
    float step_count = ceil(distance_to_light);
    for (float step_index = 1.0; step_index < step_count; step_index += 1.0) {
        vec2 ray_position = source_position + ray * (step_index / step_count);
        if (occluder_alpha(ray_position) >= 0.5) {
            return 0.0;
        }
    }
    return 1.0;
}
vec2 area_sample_position(int index) {
    const vec2 sample_offsets[4] = vec2[4](
        vec2(-0.25, -0.25),
        vec2(0.25, -0.25),
        vec2(-0.25, 0.25),
        vec2(0.25, 0.25)
    );
    vec2 local_offset = sample_offsets[index] * u_shape.xy;
    float rotation_cos = cos(u_shape.z);
    float rotation_sin = sin(u_shape.z);
    vec2 rotated_offset = vec2(
        local_offset.x * rotation_cos - local_offset.y * rotation_sin,
        local_offset.x * rotation_sin + local_offset.y * rotation_cos
    );
    return u_source.xy + rotated_offset;
}
void main() {
    vec2 sample_position = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    int kind = int(u_shape.w);
    if (kind == 3) {
        float visibility_0 = visible_to_source(sample_position, area_sample_position(0), u_source.z);
        float visibility_1 = visible_to_source(sample_position, area_sample_position(1), u_source.z);
        float visibility_2 = visible_to_source(sample_position, area_sample_position(2), u_source.z);
        float visibility_3 = visible_to_source(sample_position, area_sample_position(3), u_source.z);
        out_color = vec4(visibility_0, visibility_1, visibility_2, visibility_3);
        return;
    }
    float visibility = visible_to_source(sample_position, u_source.xy, u_source.z);
    out_color = vec4(visibility);
}
";

pub(super) struct OcclusionMaskRenderer {
    owner: Rc<GlContext>,
    program: glow::Program,
    scene: glow::UniformLocation,
    resolution: glow::UniformLocation,
    source: glow::UniformLocation,
    shape: glow::UniformLocation,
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
                gl.get_uniform_location(program, "u_source"),
                gl.get_uniform_location(program, "u_shape"),
            )
        };
        let (Some(scene), Some(resolution), Some(source), Some(shape)) = locations else {
            unsafe { gl.delete_program(program) };
            return Err("WebGL2 occlusion shader is missing required uniforms".to_owned());
        };
        Ok(Self { owner, program, scene, resolution, source, shape })
    }

    pub(super) fn render(
        &self,
        renderer: &WebLightingRenderer,
        occluders: &WebRenderTarget,
        destination: &WebRenderTarget,
        geometry: LightPassGeometry,
    ) -> Result<(), String> {
        let (source, shape) = match geometry {
            LightPassGeometry::Point { center, radius, .. } => {
                ([center[0], center[1], radius.max(0.0), 0.0], [0.0; 4])
            }
            LightPassGeometry::Spot { origin, range, .. } => (
                [origin[0], origin[1], range.max(0.0), 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ),
            LightPassGeometry::Area {
                center,
                width,
                height,
                rotation_radians,
                range,
                ..
            } => (
                [center[0], center[1], range.max(0.0), 0.0],
                [width.max(0.0), height.max(0.0), rotation_radians, 3.0],
            ),
        };
        renderer.draw_custom_pass(
            occluders,
            None,
            None,
            destination,
            self.program,
            "light visibility mask",
            &self.scene,
            None,
            None,
            |gl, width, height| unsafe {
                gl.uniform_2_f32(Some(&self.resolution), width as f32, height as f32);
                gl.uniform_4_f32(Some(&self.source), source[0], source[1], source[2], source[3]);
                gl.uniform_4_f32(Some(&self.shape), shape[0], shape[1], shape[2], shape[3]);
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
