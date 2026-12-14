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
uniform vec2 u_center;
uniform vec2 u_size;
uniform float u_rotation;
uniform float u_range;
uniform float u_attenuation;
uniform float u_shadow_softness;
uniform float u_shadow_strength;
out vec4 out_color;
vec3 decode_radiance(vec3 encoded) {
    vec3 bounded = min(encoded, vec3(0.999));
    return bounded / max(vec3(1.0) - bounded, vec3(0.001));
}
vec3 encode_radiance(vec3 radiance) {
    vec3 nonnegative = max(radiance, vec3(0.0));
    return nonnegative / (vec3(1.0) + nonnegative);
}
float distance_to_rectangle(vec2 pixel_position) {
    float rotation_cos = cos(u_rotation);
    float rotation_sin = sin(u_rotation);
    vec2 offset = pixel_position - u_center;
    vec2 local_position = vec2(
        offset.x * rotation_cos + offset.y * rotation_sin,
        -offset.x * rotation_sin + offset.y * rotation_cos
    );
    vec2 half_size = max(u_size, vec2(0.0)) * 0.5;
    vec2 rectangle_offset = abs(local_position) - half_size;
    return length(max(rectangle_offset, vec2(0.0)));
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
    float distance_to_source = distance_to_rectangle(pixel_position);
    if (distance_to_source > u_range) {
        out_color = accumulated;
        return;
    }
    float normalized = clamp(1.0 - distance_to_source / max(u_range, 0.0001), 0.0, 1.0);
    float falloff = pow(normalized, max(u_attenuation, 0.0));
    float visibility = filtered_visibility(
        u_illumination,
        v_uv,
        u_has_visibility_mask,
        u_shadow_softness,
        u_shadow_strength,
        u_resolution
    );
    vec3 direct_radiance = u_color * max(u_intensity, 0.0) * falloff * visibility;
    out_color = vec4(encode_radiance(decode_radiance(accumulated.rgb) + direct_radiance), accumulated.a);
}
";
