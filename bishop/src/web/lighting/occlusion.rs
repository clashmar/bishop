use std::rc::Rc;

use glow::HasContext;

use super::super::gl_context::GlContext;
use super::{link_program, WebLightingRenderer, VERTEX_SHADER};
use crate::material::{LightPassGeometry, LightVisibilityParams};
use crate::Rect;
use crate::web::target::WebRenderTarget;

const FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
uniform sampler2D u_scene;
uniform sampler2D u_occluders;
uniform vec2 u_resolution;
uniform vec4 u_source;
uniform vec4 u_shape;
uniform vec4 u_direction_angles;
uniform vec4 u_occluder_bounds;
uniform float u_pixel_grid_padding;
uniform float u_shadow_fade_strength;
uniform float u_occlusion;
uniform float u_self_shadow;
out vec4 out_color;
vec2 screen_to_uv(vec2 position) {
    return vec2(position.x / u_resolution.x, 1.0 - position.y / u_resolution.y);
}
float occluder_alpha(vec2 position) {
    return texture(u_occluders, screen_to_uv(position)).a;
}
bool segment_intersects_occluder_bounds(vec2 start_position, vec2 end_position) {
    vec2 raw_bounds_min = u_occluder_bounds.xy;
    vec2 raw_bounds_max = u_occluder_bounds.zw;
    if (raw_bounds_max.x <= raw_bounds_min.x || raw_bounds_max.y <= raw_bounds_min.y) {
        return false;
    }
    vec2 bounds_min = raw_bounds_min - vec2(1.0);
    vec2 bounds_max = raw_bounds_max + vec2(1.0);
    vec2 direction = end_position - start_position;
    float entry = 0.0;
    float exit = 1.0;
    if (abs(direction.x) <= 0.0001) {
        if (start_position.x < bounds_min.x || start_position.x > bounds_max.x) {
            return false;
        }
    } else {
        float first = (bounds_min.x - start_position.x) / direction.x;
        float second = (bounds_max.x - start_position.x) / direction.x;
        entry = max(entry, min(first, second));
        exit = min(exit, max(first, second));
    }
    if (entry > exit) {
        return false;
    }
    if (abs(direction.y) <= 0.0001) {
        if (start_position.y < bounds_min.y || start_position.y > bounds_max.y) {
            return false;
        }
    } else {
        float first = (bounds_min.y - start_position.y) / direction.y;
        float second = (bounds_max.y - start_position.y) / direction.y;
        entry = max(entry, min(first, second));
        exit = min(exit, max(first, second));
    }
    return entry <= exit;
}
float distance_to_target_edge(vec2 position, vec2 direction) {
    float edge_distance = u_resolution.x + u_resolution.y;
    if (direction.x > 0.0001) {
        edge_distance = min(edge_distance, (u_resolution.x - position.x) / direction.x);
    } else if (direction.x < -0.0001) {
        edge_distance = min(edge_distance, -position.x / direction.x);
    }
    if (direction.y > 0.0001) {
        edge_distance = min(edge_distance, (u_resolution.y - position.y) / direction.y);
    } else if (direction.y < -0.0001) {
        edge_distance = min(edge_distance, -position.y / direction.y);
    }
    return max(edge_distance, 0.0);
}
float apply_occluder_transmission(float previous_visibility, float blocker_distance, float shadow_reach) {
    float fade_strength = clamp(u_shadow_fade_strength, 0.0, 1.0);
    float occlusion_amount = clamp(u_occlusion, 0.0, 1.0);
    float transmitted_visibility = 1.0 - occlusion_amount;
    float distance_fraction = clamp(blocker_distance / max(shadow_reach, 1.0), 0.0, 1.0);
    float fade_amount = distance_fraction * fade_strength;
    return previous_visibility * mix(transmitted_visibility, 1.0, fade_amount);
}
float apply_self_shadow_depth(
    float previous_visibility,
    float contiguous_coverage_distance,
    vec2 shadow_direction
) {
    vec2 bounds_size = max(u_occluder_bounds.zw - u_occluder_bounds.xy, vec2(1.0));
    float self_shadow_depth = max(dot(bounds_size, abs(shadow_direction)), 1.0);
    float self_shadow_amount = smoothstep(0.0, self_shadow_depth, contiguous_coverage_distance);
    float occlusion_amount = clamp(u_occlusion, 0.0, 1.0);
    return previous_visibility * (1.0 - occlusion_amount * self_shadow_amount);
}
float visible_to_source(vec2 sample_position, vec2 source_position, float max_distance, float previous_visibility) {
    vec2 ray = sample_position - source_position;
    float distance_to_light = length(ray);
    if (distance_to_light <= 1.0 || distance_to_light >= max_distance) {
        return previous_visibility;
    }
    if (!segment_intersects_occluder_bounds(source_position, sample_position)) {
        return previous_visibility;
    }
    bool receiver_is_covered = occluder_alpha(sample_position) >= 0.5;
    if (receiver_is_covered && u_self_shadow < 0.5) {
        return previous_visibility;
    }
    bool has_left_receiver_coverage = !receiver_is_covered;
    float contiguous_coverage_distance = 0.0;
    float step_count = ceil(distance_to_light);
    vec2 shadow_direction = normalize(ray);
    for (float step_index = step_count - 1.0; step_index >= 1.0; step_index -= 1.0) {
        vec2 ray_position = source_position + ray * (step_index / step_count);
        bool ray_position_is_covered = occluder_alpha(ray_position) >= 0.5;
        if (!has_left_receiver_coverage) {
            if (ray_position_is_covered) {
                contiguous_coverage_distance += distance_to_light / step_count;
            } else {
                has_left_receiver_coverage = true;
            }
        } else if (ray_position_is_covered) {
            float blocker_distance = distance_to_light * (1.0 - step_index / step_count);
            float shadow_reach = min(
                max_distance - distance(source_position, ray_position),
                distance_to_target_edge(ray_position, shadow_direction)
            );
            return apply_occluder_transmission(previous_visibility, blocker_distance, shadow_reach);
        }
    }
    if (receiver_is_covered) {
        return apply_self_shadow_depth(previous_visibility, contiguous_coverage_distance, shadow_direction);
    }
    return previous_visibility;
}
float visible_to_directional(vec2 sample_position, vec2 direction, float previous_visibility) {
    bool receiver_is_covered = occluder_alpha(sample_position) >= 0.5;
    if (receiver_is_covered && u_self_shadow < 0.5) {
        return previous_visibility;
    }
    bool has_left_receiver_coverage = !receiver_is_covered;
    float contiguous_coverage_distance = 0.0;
    vec2 ray = -normalize(direction);
    float distance_to_edge = distance_to_target_edge(sample_position, ray);
    vec2 edge_position = sample_position + ray * distance_to_edge;
    if (!segment_intersects_occluder_bounds(sample_position, edge_position)) {
        return previous_visibility;
    }
    float step_count = ceil(distance_to_edge);
    for (float step_index = 1.0; step_index < step_count; step_index += 1.0) {
        vec2 blocker_position = sample_position + ray * step_index;
        bool blocker_is_covered = occluder_alpha(blocker_position) >= 0.5;
        if (!has_left_receiver_coverage) {
            if (blocker_is_covered) {
                contiguous_coverage_distance += 1.0;
            } else {
                has_left_receiver_coverage = true;
            }
        } else if (blocker_is_covered) {
            float shadow_reach = distance_to_target_edge(blocker_position, -ray);
            return apply_occluder_transmission(previous_visibility, step_index, shadow_reach);
        }
    }
    if (receiver_is_covered) {
        return apply_self_shadow_depth(previous_visibility, contiguous_coverage_distance, ray);
    }
    return previous_visibility;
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
float distance_to_area_rectangle(vec2 position) {
    float rotation_cos = cos(u_shape.z);
    float rotation_sin = sin(u_shape.z);
    vec2 offset = position - u_source.xy;
    vec2 local_position = vec2(
        offset.x * rotation_cos + offset.y * rotation_sin,
        -offset.x * rotation_sin + offset.y * rotation_cos
    );
    vec2 rectangle_offset = abs(local_position) - max(u_shape.xy, vec2(0.0)) * 0.5;
    return length(max(rectangle_offset, vec2(0.0)));
}
bool outside_light_bounds(vec2 sample_position) {
    int kind = int(u_shape.w);
    if (kind == 2) {
        return false;
    }
    float distance_to_source = distance(sample_position, u_source.xy);
    if (kind == 3) {
        distance_to_source = distance_to_area_rectangle(sample_position);
    }
    if (distance_to_source > u_source.z + u_pixel_grid_padding) {
        return true;
    }
    if (kind == 1) {
        vec2 from_source = sample_position - u_source.xy;
        float distance_to_light = length(from_source);
        if (distance_to_light <= u_pixel_grid_padding) {
            return false;
        }
        vec2 direction = normalize(u_direction_angles.xy);
        float cosine = distance_to_light > 0.0001
            ? dot(normalize(from_source), direction)
            : 1.0;
        float angular_padding = asin(clamp(u_pixel_grid_padding / distance_to_light, 0.0, 1.0));
        float inner_angle = u_direction_angles.z;
        float outer_angle = u_direction_angles.w <= inner_angle
            ? inner_angle
            : u_direction_angles.w;
        return cosine < cos(outer_angle * 0.5 + angular_padding);
    }
    return false;
}
void main() {
    vec2 sample_position = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    vec2 uv = screen_to_uv(sample_position);
    vec4 previous = texture(u_scene, uv);
    float previous_visibility = previous.a;
    float coverage = step(0.5, occluder_alpha(sample_position));
    float combined_coverage = max(previous.r, coverage);
    if (outside_light_bounds(sample_position)) {
        out_color = vec4(combined_coverage, previous_visibility, previous_visibility, previous_visibility);
        return;
    }
    int kind = int(u_shape.w);
    if (kind == 2) {
        float visibility = visible_to_directional(sample_position, u_direction_angles.xy, previous_visibility);
        out_color = vec4(combined_coverage, visibility, visibility, visibility);
        return;
    }
    if (kind == 3) {
        float visibility_0 = visible_to_source(sample_position, area_sample_position(0), u_source.z, previous_visibility);
        float visibility_1 = visible_to_source(sample_position, area_sample_position(1), u_source.z, previous_visibility);
        float visibility_2 = visible_to_source(sample_position, area_sample_position(2), u_source.z, previous_visibility);
        float visibility_3 = visible_to_source(sample_position, area_sample_position(3), u_source.z, previous_visibility);
        float visibility = (visibility_0 + visibility_1 + visibility_2 + visibility_3) * 0.25;
        out_color = vec4(combined_coverage, visibility, visibility, visibility);
        return;
    }
    float visibility = visible_to_source(sample_position, u_source.xy, u_source.z, previous_visibility);
    out_color = vec4(combined_coverage, visibility, visibility, visibility);
}
";

pub(super) struct OcclusionMaskRenderer {
    owner: Rc<GlContext>,
    program: glow::Program,
    scene: glow::UniformLocation,
    occluders: glow::UniformLocation,
    resolution: glow::UniformLocation,
    source: glow::UniformLocation,
    shape: glow::UniformLocation,
    direction_angles: glow::UniformLocation,
    occluder_bounds: glow::UniformLocation,
    pixel_grid_padding: glow::UniformLocation,
    shadow_fade_strength: glow::UniformLocation,
    occlusion: glow::UniformLocation,
    self_shadow: glow::UniformLocation,
}

impl OcclusionMaskRenderer {
    pub(super) fn new(owner: Rc<GlContext>) -> Result<Self, String> {
        owner.make_current()?;
        let program = unsafe { link_program(&owner.gl, VERTEX_SHADER, FRAGMENT_SHADER)? };
        let gl = &owner.gl;
        let locations = unsafe {
            (
                gl.get_uniform_location(program, "u_scene"),
                gl.get_uniform_location(program, "u_occluders"),
                gl.get_uniform_location(program, "u_resolution"),
                gl.get_uniform_location(program, "u_source"),
                gl.get_uniform_location(program, "u_shape"),
                gl.get_uniform_location(program, "u_direction_angles"),
                gl.get_uniform_location(program, "u_occluder_bounds"),
                gl.get_uniform_location(program, "u_pixel_grid_padding"),
                gl.get_uniform_location(program, "u_shadow_fade_strength"),
                gl.get_uniform_location(program, "u_occlusion"),
                gl.get_uniform_location(program, "u_self_shadow"),
            )
        };
        let (
            Some(scene),
            Some(occluders),
            Some(resolution),
            Some(source),
            Some(shape),
            Some(direction_angles),
            Some(occluder_bounds),
            Some(pixel_grid_padding),
            Some(shadow_fade_strength),
            Some(occlusion),
            Some(self_shadow),
        ) = locations else {
            unsafe { gl.delete_program(program) };
            return Err("WebGL2 occlusion shader is missing required uniforms".to_owned());
        };
        Ok(Self {
            owner,
            program,
            scene,
            occluders,
            resolution,
            source,
            shape,
            direction_angles,
            occluder_bounds,
            pixel_grid_padding,
            shadow_fade_strength,
            occlusion,
            self_shadow,
        })
    }

    pub(super) fn render(
        &self,
        renderer: &WebLightingRenderer,
        occluders: &WebRenderTarget,
        previous_visibility: &WebRenderTarget,
        destination: &WebRenderTarget,
        params: LightVisibilityParams,
    ) -> Result<(), String> {
        let LightVisibilityParams {
            geometry,
            occluder_bounds,
            pixel_grid_cull_padding,
            shadow_fade_strength,
            occlusion,
            self_shadow_receiver,
        } = params;
        let (source, shape, direction_angles) = match geometry {
            LightPassGeometry::Point { center, radius, .. } => (
                [center[0], center[1], radius.max(0.0), 0.0],
                [0.0; 4],
                [0.0; 4],
            ),
            LightPassGeometry::Spot {
                origin,
                direction,
                range,
                inner_angle_radians,
                outer_angle_radians,
                ..
            } => (
                [origin[0], origin[1], range.max(0.0), 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [
                    direction[0],
                    direction[1],
                    inner_angle_radians,
                    outer_angle_radians,
                ],
            ),
            LightPassGeometry::Directional { direction } => (
                [0.0; 4],
                [0.0, 0.0, 0.0, 2.0],
                [direction[0], direction[1], 0.0, 0.0],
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
                [0.0; 4],
            ),
        };
        renderer.draw_custom_pass(
            previous_visibility,
            Some(occluders),
            None,
            destination,
            self.program,
            "light visibility mask",
            &self.scene,
            Some(&self.occluders),
            None,
            |gl, width, height| unsafe {
                gl.uniform_2_f32(Some(&self.resolution), width as f32, height as f32);
                gl.uniform_1_f32(Some(&self.occlusion), occlusion.clamp(0.0, 1.0));
                gl.uniform_1_f32(
                    Some(&self.self_shadow),
                    if self_shadow_receiver { 1.0 } else { 0.0 },
                );
                gl.uniform_4_f32(Some(&self.source), source[0], source[1], source[2], source[3]);
                gl.uniform_4_f32(Some(&self.shape), shape[0], shape[1], shape[2], shape[3]);
                gl.uniform_4_f32(
                    Some(&self.direction_angles),
                    direction_angles[0],
                    direction_angles[1],
                    direction_angles[2],
                    direction_angles[3],
                );
                let bounds = occluder_bounds
                    .map(|bounds| [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()])
                    .unwrap_or([0.0; 4]);
                gl.uniform_4_f32(
                    Some(&self.occluder_bounds),
                    bounds[0],
                    bounds[1],
                    bounds[2],
                    bounds[3],
                );
                gl.uniform_1_f32(
                    Some(&self.pixel_grid_padding),
                    pixel_grid_cull_padding.max(0.0),
                );
                gl.uniform_1_f32(
                    Some(&self.shadow_fade_strength),
                    shadow_fade_strength.clamp(0.0, 1.0),
                );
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
