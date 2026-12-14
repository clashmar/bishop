use std::rc::Rc;

use glow::HasContext;

use super::super::gl_context::GlContext;

#[derive(Clone, Copy)]
pub(super) enum PassKind {
    Ambient,
    Point,
    Spot,
    Directional,
    Area,
    Composite,
}

impl PassKind {
    fn name(self) -> &'static str {
        match self {
            Self::Ambient => "ambient",
            Self::Point => "point-light",
            Self::Spot => "spot-light",
            Self::Directional => "directional-light",
            Self::Area => "area-light",
            Self::Composite => "composite",
        }
    }
}

pub(super) struct PassProgram {
    owner: Rc<GlContext>,
    pub(super) program: glow::Program,
    pub(super) scene: glow::UniformLocation,
    pub(super) illumination: Option<glow::UniformLocation>,
    pub(super) has_visibility_mask: Option<glow::UniformLocation>,
    pub(super) shadow_softness: Option<glow::UniformLocation>,
    pub(super) shadow_strength: Option<glow::UniformLocation>,
    pub(super) resolution: Option<glow::UniformLocation>,
    pub(super) color: glow::UniformLocation,
    pub(super) exposure: Option<glow::UniformLocation>,
    pub(super) darkness: Option<glow::UniformLocation>,
    pub(super) center: Option<glow::UniformLocation>,
    pub(super) intensity: Option<glow::UniformLocation>,
    pub(super) radius: Option<glow::UniformLocation>,
    pub(super) attenuation: Option<glow::UniformLocation>,
    pub(super) pixel_size: Option<glow::UniformLocation>,
    pub(super) pixelated: Option<glow::UniformLocation>,
    pub(super) pixel_grid_origin: Option<glow::UniformLocation>,
    pub(super) origin: Option<glow::UniformLocation>,
    pub(super) direction: Option<glow::UniformLocation>,
    pub(super) inner_angle: Option<glow::UniformLocation>,
    pub(super) outer_angle: Option<glow::UniformLocation>,
    pub(super) size: Option<glow::UniformLocation>,
    pub(super) rotation: Option<glow::UniformLocation>,
    pub(super) range: Option<glow::UniformLocation>,
}

impl PassProgram {
    pub(super) fn new(
        owner: Rc<GlContext>,
        fragment_source: &str,
        kind: PassKind,
    ) -> Result<Self, String> {
        let fragment_source = add_shared_visibility_shader(fragment_source, kind)?;
        let program = unsafe {
            link_program(&owner.gl, super::VERTEX_SHADER, &fragment_source)?
        };
        let gl = &owner.gl;
        let locations = unsafe {
            (
                gl.get_uniform_location(program, "u_scene"),
                gl.get_uniform_location(program, "u_illumination"),
                gl.get_uniform_location(program, "u_has_visibility_mask"),
                gl.get_uniform_location(program, "u_shadow_softness"),
                gl.get_uniform_location(program, "u_shadow_strength"),
                gl.get_uniform_location(program, "u_resolution"),
                gl.get_uniform_location(program, "u_color"),
                gl.get_uniform_location(program, "u_exposure"),
                gl.get_uniform_location(program, "u_darkness"),
                gl.get_uniform_location(program, "u_center"),
                gl.get_uniform_location(program, "u_intensity"),
                gl.get_uniform_location(program, "u_radius"),
                gl.get_uniform_location(program, "u_attenuation"),
                gl.get_uniform_location(program, "u_pixel_size"),
                gl.get_uniform_location(program, "u_pixelated"),
                gl.get_uniform_location(program, "u_pixel_grid_origin"),
                gl.get_uniform_location(program, "u_origin"),
                gl.get_uniform_location(program, "u_direction"),
                gl.get_uniform_location(program, "u_inner_angle"),
                gl.get_uniform_location(program, "u_outer_angle"),
                gl.get_uniform_location(program, "u_size"),
                gl.get_uniform_location(program, "u_rotation"),
                gl.get_uniform_location(program, "u_range"),
            )
        };
        let (
            scene,
            illumination,
            has_visibility_mask,
            shadow_softness,
            shadow_strength,
            resolution,
            color,
            exposure,
            darkness,
            center,
            intensity,
            radius,
            attenuation,
            pixel_size,
            pixelated,
            pixel_grid_origin,
            origin,
            direction,
            inner_angle,
            outer_angle,
            size,
            rotation,
            range,
        ) = locations;
        let (Some(scene), Some(color)) = (scene, color) else {
            unsafe { gl.delete_program(program) };
            return Err(format!("WebGL2 {} shader is missing source or color uniforms", kind.name()));
        };
        let required = match kind {
            PassKind::Ambient => vec![exposure.as_ref(), darkness.as_ref()],
            PassKind::Point => vec![
                resolution.as_ref(), center.as_ref(), intensity.as_ref(),
                radius.as_ref(), attenuation.as_ref(), pixel_size.as_ref(), pixelated.as_ref(),
                pixel_grid_origin.as_ref(), illumination.as_ref(), has_visibility_mask.as_ref(),
                shadow_softness.as_ref(), shadow_strength.as_ref(),
            ],
            PassKind::Spot => vec![
                resolution.as_ref(), intensity.as_ref(), pixel_size.as_ref(),
                pixelated.as_ref(), pixel_grid_origin.as_ref(), origin.as_ref(), direction.as_ref(),
                range.as_ref(), attenuation.as_ref(), inner_angle.as_ref(), outer_angle.as_ref(),
                illumination.as_ref(),
                has_visibility_mask.as_ref(),
                shadow_softness.as_ref(),
                shadow_strength.as_ref(),
            ],
            PassKind::Directional => vec![
                resolution.as_ref(), intensity.as_ref(), illumination.as_ref(),
                has_visibility_mask.as_ref(), shadow_softness.as_ref(), shadow_strength.as_ref(),
            ],
            PassKind::Area => vec![
                resolution.as_ref(), intensity.as_ref(), pixel_size.as_ref(),
                pixelated.as_ref(), pixel_grid_origin.as_ref(), center.as_ref(), size.as_ref(),
                rotation.as_ref(), range.as_ref(), attenuation.as_ref(), illumination.as_ref(),
                has_visibility_mask.as_ref(), shadow_softness.as_ref(), shadow_strength.as_ref(),
            ],
            PassKind::Composite => vec![resolution.as_ref(), illumination.as_ref()],
        };
        if required.into_iter().any(|location| location.is_none()) {
            unsafe { gl.delete_program(program) };
            return Err(format!("WebGL2 {} shader is missing required uniforms", kind.name()));
        }
        Ok(Self {
            owner,
            program,
            scene,
            illumination,
            has_visibility_mask,
            shadow_softness,
            shadow_strength,
            resolution,
            color,
            exposure,
            darkness,
            center,
            intensity,
            radius,
            attenuation,
            pixel_size,
            pixelated,
            pixel_grid_origin,
            origin,
            direction,
            inner_angle,
            outer_angle,
            size,
            rotation,
            range,
        })
    }
}

fn add_shared_visibility_shader(fragment_source: &str, kind: PassKind) -> Result<String, String> {
    if !matches!(kind, PassKind::Point | PassKind::Spot | PassKind::Directional | PassKind::Area) {
        return Ok(fragment_source.to_owned());
    }
    let Some((version, body)) = fragment_source.split_once("precision highp float;\n") else {
        return Err(format!("WebGL2 {} shader is missing its precision declaration", kind.name()));
    };
    Ok(format!(
        "{version}precision highp float;\n{}\n{body}",
        include_str!("soft_shadow_visibility.glsl"),
    ))
}

impl Drop for PassProgram {
    fn drop(&mut self) {
        if self.owner.make_current().is_ok() {
            unsafe { self.owner.gl.delete_program(self.program) };
        }
    }
}

pub(in crate::web) unsafe fn link_program(
    gl: &glow::Context,
    vertex_source: &str,
    fragment_source: &str,
) -> Result<glow::Program, String> {
    let vertex = unsafe { compile_shader(gl, glow::VERTEX_SHADER, vertex_source)? };
    let fragment = match unsafe { compile_shader(gl, glow::FRAGMENT_SHADER, fragment_source) } {
        Ok(fragment) => fragment,
        Err(error) => {
            unsafe { gl.delete_shader(vertex) };
            return Err(error);
        }
    };
    let result = unsafe {
        match gl.create_program() {
            Ok(program) => {
                gl.attach_shader(program, vertex);
                gl.attach_shader(program, fragment);
                gl.link_program(program);
                if gl.get_program_link_status(program) {
                    Ok(program)
                } else {
                    let error = gl.get_program_info_log(program);
                    gl.delete_program(program);
                    Err(format!("WebGL2 lighting program link failed: {error}"))
                }
            }
            Err(error) => Err(error),
        }
    };
    unsafe {
        gl.delete_shader(vertex);
        gl.delete_shader(fragment);
    }
    result
}

unsafe fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    let shader = unsafe { gl.create_shader(kind)? };
    unsafe {
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let error = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            return Err(format!("WebGL2 lighting shader compile failed: {error}"));
        }
    }
    Ok(shader)
}
