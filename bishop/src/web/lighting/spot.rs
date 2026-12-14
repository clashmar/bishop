pub(super) const FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_illumination;
uniform bool u_has_visibility_mask;
uniform vec2 u_resolution;
uniform vec3 u_color;
uniform float u_intensity;
uniform float u_pixel_size;
uniform bool u_pixelated;
uniform vec2 u_pixel_grid_origin;
uniform vec2 u_origin;
uniform vec2 u_direction;
uniform float u_range;
uniform float u_attenuation;
uniform float u_shadow_softness;
uniform float u_shadow_strength;
uniform float u_inner_angle;
uniform float u_outer_angle;
out vec4 out_color;
vec3 decode_radiance(vec3 encoded) {
    vec3 bounded = min(encoded, vec3(0.999));
    return bounded / max(vec3(1.0) - bounded, vec3(0.001));
}
vec3 encode_radiance(vec3 radiance) {
    vec3 nonnegative = max(radiance, vec3(0.0));
    return nonnegative / (vec3(1.0) + nonnegative);
}
void main() {
    vec4 accumulated = texture(u_scene, v_uv);
    vec2 pixel_position = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    if (u_pixelated) {
        float pixel_size = max(u_pixel_size, 1.0);
        vec2 grid_position = pixel_position - u_pixel_grid_origin;
        vec2 pixel = floor(grid_position / pixel_size) * pixel_size
            + vec2(pixel_size * 0.5) + u_pixel_grid_origin;
        pixel_position = clamp(pixel, vec2(0.5), u_resolution - vec2(0.5));
    }
    vec2 from_light = pixel_position - u_origin;
    float distance_to_light = length(from_light);
    float normalized = clamp(1.0 - distance_to_light / max(u_range, 0.0001), 0.0, 1.0);
    float radial_falloff = pow(normalized, max(u_attenuation, 0.0));
    float cosine = distance_to_light > 0.0001
        ? dot(normalize(from_light), normalize(u_direction))
        : 1.0;
    float smooth_cone = smoothstep(cos(u_outer_angle * 0.5), cos(u_inner_angle * 0.5), cosine);
    float hard_cone = cosine >= cos(u_inner_angle * 0.5) ? 1.0 : 0.0;
    float cone = u_outer_angle <= u_inner_angle ? hard_cone : smooth_cone;
    if (distance_to_light > u_range || cone <= 0.0) {
        out_color = accumulated;
        return;
    }
    float visibility = filtered_visibility(
        u_illumination,
        v_uv,
        u_has_visibility_mask,
        u_shadow_softness,
        u_shadow_strength,
        u_resolution
    );
    vec3 direct_radiance = u_color * max(u_intensity, 0.0) * radial_falloff * cone * visibility;
    out_color = vec4(encode_radiance(decode_radiance(accumulated.rgb) + direct_radiance), accumulated.a);
}
";
