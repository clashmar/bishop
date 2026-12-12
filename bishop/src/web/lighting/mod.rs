//! Fixed fullscreen lighting passes for the WebGL2 backend.

use glow::HasContext;
use std::rc::Rc;

use super::gl_context::GlContext;
use super::target::WebRenderTarget;
use crate::material::{
    AmbientPassParams, LightPassGeometry, LightPassParams, LightVisibilityParams,
    SHADOW_STRENGTH_MAX, SHADOW_STRENGTH_MIN,
};

mod area;
mod context;
mod directional;
mod occlusion;
mod point;
mod program;
mod spot;

use occlusion::OcclusionMaskRenderer;
pub(in crate::web) use program::link_program;
use program::{PassKind, PassProgram};

pub(super) const VERTEX_SHADER: &str = "#version 300 es
layout(location = 0) in vec2 a_position;
layout(location = 1) in vec2 a_uv;
uniform vec2 u_resolution;
out vec2 v_uv;
void main() {
    vec2 clip = a_position / u_resolution * 2.0 - 1.0;
    gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
    v_uv = a_uv;
}
";

const AMBIENT_FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform vec3 u_color;
uniform float u_exposure;
uniform float u_darkness;
out vec4 out_color;
vec3 encode_radiance(vec3 radiance) {
    vec3 nonnegative = max(radiance, vec3(0.0));
    return nonnegative / (vec3(1.0) + nonnegative);
}
void main() {
    vec4 base = texture(u_scene, v_uv);
    vec3 ambient = u_color * max(u_exposure, 0.0) * (1.0 - clamp(u_darkness, 0.0, 1.0));
    out_color = vec4(encode_radiance(ambient), base.a);
}
";

const COMPOSITE_FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_illumination;
uniform vec2 u_resolution;
uniform vec3 u_color;
out vec4 out_color;
vec3 decode_radiance(vec3 encoded) {
    vec3 bounded = min(encoded, vec3(0.999));
    return bounded / max(vec3(1.0) - bounded, vec3(0.001));
}
vec3 soft_knee_tone_map(vec3 radiance) {
    vec3 knee = vec3(0.75);
    vec3 shoulder = max(radiance - knee, vec3(0.0));
    return min(radiance, knee) + vec3(0.25) * (vec3(1.0) - exp(-shoulder / vec3(0.25)));
}
void main() {
    vec2 uv = (floor(v_uv * u_resolution) + vec2(0.5)) / u_resolution;
    vec4 albedo = texture(u_scene, uv);
    vec3 encoded_illumination = texture(u_illumination, uv).rgb;
    vec3 straight_albedo = albedo.rgb / max(albedo.a, 0.000001);
    vec3 mapped = soft_knee_tone_map(straight_albedo * decode_radiance(encoded_illumination));
    out_color = vec4(mapped * u_color, albedo.a);
}
";

pub(crate) struct WebLightingRenderer {
    owner: Rc<GlContext>,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    ambient: PassProgram,
    point: PassProgram,
    spot: PassProgram,
    directional: PassProgram,
    area: PassProgram,
    composite: PassProgram,
    occlusion: OcclusionMaskRenderer,
}

impl WebLightingRenderer {
    pub(crate) fn new(owner: Rc<GlContext>) -> Result<Self, String> {
        owner.make_current()?;
        let occlusion = OcclusionMaskRenderer::new(Rc::clone(&owner))?;
        let ambient = PassProgram::new(
            Rc::clone(&owner),
            AMBIENT_FRAGMENT_SHADER,
            PassKind::Ambient,
        )?;
        let point = PassProgram::new(
            Rc::clone(&owner),
            point::FRAGMENT_SHADER,
            PassKind::Point,
        )?;
        let spot = PassProgram::new(
            Rc::clone(&owner),
            spot::FRAGMENT_SHADER,
            PassKind::Spot,
        )?;
        let directional = PassProgram::new(
            Rc::clone(&owner),
            directional::FRAGMENT_SHADER,
            PassKind::Directional,
        )?;
        let area = PassProgram::new(
            Rc::clone(&owner),
            area::FRAGMENT_SHADER,
            PassKind::Area,
        )?;
        let composite = PassProgram::new(
            Rc::clone(&owner),
            COMPOSITE_FRAGMENT_SHADER,
            PassKind::Composite,
        )?;
        let vao = unsafe { owner.gl.create_vertex_array()? };
        let buffer = match unsafe { owner.gl.create_buffer() } {
            Ok(buffer) => buffer,
            Err(error) => {
                unsafe { owner.gl.delete_vertex_array(vao) };
                return Err(error);
            }
        };
        unsafe {
            owner.gl.bind_vertex_array(Some(vao));
            owner.gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            owner.gl.enable_vertex_attrib_array(0);
            owner.gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            owner.gl.enable_vertex_attrib_array(1);
            owner.gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            owner.gl.bind_vertex_array(None);
            owner.gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
        Ok(Self { owner, vao, buffer, ambient, point, spot, directional, area, composite, occlusion })
    }

    fn ambient(
        &self,
        source: &WebRenderTarget,
        destination: &WebRenderTarget,
        params: AmbientPassParams,
    ) -> Result<(), String> {
        self.draw(source, None, destination, &self.ambient, "ambient", |gl, uniforms, width, height| unsafe {
            gl.uniform_3_f32(Some(&uniforms.color), params.color[0], params.color[1], params.color[2]);
            gl.uniform_1_f32(uniforms.exposure.as_ref(), params.exposure.max(0.0));
            gl.uniform_1_f32(uniforms.darkness.as_ref(), params.darkness.clamp(0.0, 1.0));
            gl.uniform_2_f32(uniforms.resolution.as_ref(), width as f32, height as f32);
        })
    }

    fn visibility_mask(
        &self,
        occluders: &WebRenderTarget,
        previous_visibility: &WebRenderTarget,
        destination: &WebRenderTarget,
        params: LightVisibilityParams,
    ) -> Result<(), String> {
        self.occlusion.render(
            self,
            occluders,
            previous_visibility,
            destination,
            params,
        )
    }

    fn direct(
        &self,
        source: &WebRenderTarget,
        destination: &WebRenderTarget,
        visibility_mask: Option<&WebRenderTarget>,
        params: LightPassParams,
    ) -> Result<(), String> {
        let pass = match params.geometry {
            LightPassGeometry::Point { .. } => &self.point,
            LightPassGeometry::Spot { .. } => &self.spot,
            LightPassGeometry::Directional { .. } => &self.directional,
            LightPassGeometry::Area { .. } => &self.area,
        };
        self.draw(
            source,
            visibility_mask,
            destination,
            pass,
            "direct light",
            |gl, uniforms, width, height| unsafe {
            gl.uniform_2_f32(uniforms.resolution.as_ref(), width as f32, height as f32);
            gl.uniform_3_f32(Some(&uniforms.color), params.color[0], params.color[1], params.color[2]);
            gl.uniform_1_f32(uniforms.intensity.as_ref(), params.intensity.max(0.0));
            gl.uniform_1_i32(uniforms.has_visibility_mask.as_ref(), i32::from(visibility_mask.is_some()));
            gl.uniform_1_f32(uniforms.shadow_softness.as_ref(), params.shadow_softness.max(0.0));
            gl.uniform_1_f32(
                uniforms.shadow_strength.as_ref(),
                params.shadow_strength.clamp(SHADOW_STRENGTH_MIN, SHADOW_STRENGTH_MAX),
            );
            match params.geometry {
                LightPassGeometry::Point { center, radius, attenuation } => {
                    gl.uniform_2_f32(uniforms.center.as_ref(), center[0], center[1]);
                    gl.uniform_1_f32(uniforms.radius.as_ref(), radius.max(0.0));
                    gl.uniform_1_f32(uniforms.attenuation.as_ref(), attenuation.max(0.0));
                    set_sampling_uniforms(gl, uniforms, params);
                }
                LightPassGeometry::Spot {
                    origin,
                    direction,
                    range,
                    attenuation,
                    inner_angle_radians,
                    outer_angle_radians,
                } => {
                    gl.uniform_2_f32(uniforms.origin.as_ref(), origin[0], origin[1]);
                    gl.uniform_2_f32(uniforms.direction.as_ref(), direction[0], direction[1]);
                    gl.uniform_1_f32(uniforms.range.as_ref(), range.max(0.0));
                    gl.uniform_1_f32(uniforms.attenuation.as_ref(), attenuation.max(0.0));
                    gl.uniform_1_f32(uniforms.inner_angle.as_ref(), inner_angle_radians);
                    gl.uniform_1_f32(uniforms.outer_angle.as_ref(), outer_angle_radians);
                    set_sampling_uniforms(gl, uniforms, params);
                }
                LightPassGeometry::Directional { .. } => {}
                LightPassGeometry::Area {
                    center,
                    width,
                    height,
                    rotation_radians,
                    range,
                    attenuation,
                } => {
                    gl.uniform_2_f32(uniforms.center.as_ref(), center[0], center[1]);
                    gl.uniform_2_f32(uniforms.size.as_ref(), width.max(0.0), height.max(0.0));
                    gl.uniform_1_f32(uniforms.rotation.as_ref(), rotation_radians);
                    gl.uniform_1_f32(uniforms.range.as_ref(), range.max(0.0));
                    gl.uniform_1_f32(uniforms.attenuation.as_ref(), attenuation.max(0.0));
                    set_sampling_uniforms(gl, uniforms, params);
                }
            }
        })
    }

    fn composite(
        &self,
        albedo: &WebRenderTarget,
        illumination: &WebRenderTarget,
        destination: &WebRenderTarget,
    ) -> Result<(), String> {
        self.draw(albedo, Some(illumination), destination, &self.composite, "composite", |gl, uniforms, width, height| unsafe {
            gl.uniform_2_f32(uniforms.resolution.as_ref(), width as f32, height as f32);
            gl.uniform_3_f32(Some(&uniforms.color), 1.0, 1.0, 1.0);
        })
    }

    fn draw<F>(
        &self,
        source: &WebRenderTarget,
        secondary_source: Option<&WebRenderTarget>,
        destination: &WebRenderTarget,
        pass: &PassProgram,
        pass_name: &str,
        set_uniforms: F,
    ) -> Result<(), String>
    where
        F: FnOnce(&glow::Context, &PassProgram, u32, u32),
    {
        self.draw_custom_pass(
            source,
            secondary_source,
            None,
            destination,
            pass.program,
            pass_name,
            &pass.scene,
            secondary_source.and(pass.illumination.as_ref()),
            None,
            |gl, width, height| set_uniforms(gl, pass, width, height),
        )
    }

    pub(super) fn draw_custom_pass<F>(
        &self,
        source: &WebRenderTarget,
        secondary_source: Option<&WebRenderTarget>,
        tertiary_source: Option<&WebRenderTarget>,
        destination: &WebRenderTarget,
        program: glow::Program,
        pass_name: &str,
        source_uniform: &glow::UniformLocation,
        secondary_uniform: Option<&glow::UniformLocation>,
        tertiary_uniform: Option<&glow::UniformLocation>,
        set_uniforms: F,
    ) -> Result<(), String>
    where
        F: FnOnce(&glow::Context, u32, u32),
    {
        if let Some(error) = source
            .failure()
            .or_else(|| destination.failure())
            .or_else(|| secondary_source.and_then(WebRenderTarget::failure))
            .or_else(|| tertiary_source.and_then(WebRenderTarget::failure))
        {
            return Err(format!("cannot run WebGL2 {pass_name} pass: {error}"));
        }
        if !source.belongs_to(&self.owner) || !destination.belongs_to(&self.owner)
            || secondary_source.is_some_and(|target| !target.belongs_to(&self.owner))
            || tertiary_source.is_some_and(|target| !target.belongs_to(&self.owner))
        {
            return Err(format!("WebGL2 {pass_name} target belongs to another context"));
        }
        if source.texture() == destination.texture()
            || secondary_source.is_some_and(|target| {
                target.texture() == source.texture() || target.texture() == destination.texture()
            })
            || tertiary_source.is_some_and(|target| target.texture() == destination.texture())
        {
            return Err(format!("WebGL2 {pass_name} targets must be distinct"));
        }
        if source.width() != destination.width() || source.height() != destination.height()
            || secondary_source.is_some_and(|target| {
                target.width() != destination.width() || target.height() != destination.height()
            })
            || tertiary_source.is_some_and(|target| {
                target.width() != destination.width() || target.height() != destination.height()
            })
        {
            return Err(format!("WebGL2 {pass_name} targets must have matching dimensions"));
        }
        if secondary_uniform.is_some() != secondary_source.is_some()
            || tertiary_uniform.is_some() != tertiary_source.is_some()
        {
            return Err(format!("WebGL2 {pass_name} pass source bindings do not match the shader"));
        }
        let Some(framebuffer) = destination.framebuffer() else {
            return Err(format!("WebGL2 {pass_name} destination has no framebuffer"));
        };
        let Some(texture) = source.texture() else {
            return Err(format!("WebGL2 {pass_name} source has no texture"));
        };
        let secondary_texture = secondary_source
            .map(|target| {
                target
                    .texture()
                    .ok_or_else(|| format!("WebGL2 {pass_name} secondary source has no texture"))
            })
            .transpose()?;
        let tertiary_texture = tertiary_source
            .map(|target| {
                target
                    .texture()
                    .ok_or_else(|| format!("WebGL2 {pass_name} auxiliary source has no texture"))
            })
            .transpose()?;
        self.owner.make_current()?;
        let gl = &self.owner.gl;
        let width = destination.width();
        let height = destination.height();
        let vertices: [f32; 24] = [
            0.0, 0.0, 0.0, 1.0,
            width as f32, 0.0, 1.0, 1.0,
            width as f32, height as f32, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
            width as f32, height as f32, 1.0, 0.0,
            0.0, height as f32, 0.0, 0.0,
        ];
        let mut bytes = Vec::with_capacity(vertices.len() * 4);
        for value in vertices {
            bytes.extend_from_slice(&value.to_ne_bytes());
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.viewport(0, 0, width as i32, height as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(program));
            gl.uniform_1_i32(Some(source_uniform), 0);
            set_uniforms(gl, width, height);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            if let (Some(location), Some(secondary_texture)) =
                (secondary_uniform, secondary_texture)
            {
                gl.uniform_1_i32(Some(location), 1);
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(secondary_texture));
            }
            if let (Some(location), Some(tertiary_texture)) =
                (tertiary_uniform, tertiary_texture)
            {
                gl.uniform_1_i32(Some(location), 2);
                gl.active_texture(glow::TEXTURE2);
                gl.bind_texture(glow::TEXTURE_2D, Some(tertiary_texture));
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            let error = gl.get_error();
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let canvas_size = match self.owner.canvas_size() {
                Ok(size) => size,
                Err(_) => (width as i32, height as i32),
            };
            gl.viewport(0, 0, canvas_size.0, canvas_size.1);
            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            if error != glow::NO_ERROR {
                return Err(format!("WebGL2 {pass_name} pass failed: GL error {error}"));
            }
        }
        Ok(())
    }
}

impl Drop for WebLightingRenderer {
    fn drop(&mut self) {
        if self.owner.make_current().is_ok() {
            unsafe {
                self.owner.gl.delete_buffer(self.buffer);
                self.owner.gl.delete_vertex_array(self.vao);
            }
        }
    }
}


fn set_sampling_uniforms(
    gl: &glow::Context,
    uniforms: &PassProgram,
    params: LightPassParams,
) {
    unsafe {
        gl.uniform_1_f32(uniforms.pixel_size.as_ref(), params.pixel_size.max(1.0));
        gl.uniform_1_i32(uniforms.pixelated.as_ref(), i32::from(params.pixelated));
        gl.uniform_2_f32(
            uniforms.pixel_grid_origin.as_ref(),
            params.pixel_grid_origin[0],
            params.pixel_grid_origin[1],
        );
    }
}
