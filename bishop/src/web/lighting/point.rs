pub(super) const FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_illumination;
uniform bool u_has_visibility_mask;
uniform vec2 u_center;
uniform vec2 u_resolution;
uniform vec3 u_color;
uniform float u_intensity;
uniform float u_radius;
uniform float u_attenuation;
uniform float u_shadow_softness;
uniform float u_shadow_strength;
uniform float u_pixel_size;
uniform bool u_pixelated;
uniform vec2 u_pixel_grid_origin;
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
    float radius = max(u_radius, 0.0);
    if (radius <= 0.0) {
        out_color = accumulated;
        return;
    }
    vec2 pixel_position = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    if (u_pixelated) {
        float pixel_size = max(u_pixel_size, 1.0);
        vec2 grid_position = pixel_position - u_pixel_grid_origin;
        vec2 pixel = floor(grid_position / pixel_size) * pixel_size
            + vec2(pixel_size * 0.5) + u_pixel_grid_origin;
        pixel_position = clamp(pixel, vec2(0.5), u_resolution - vec2(0.5));
    }
    float distance_to_light = distance(pixel_position, u_center);
    if (distance_to_light > radius) {
        out_color = accumulated;
        return;
    }
    float normalized = clamp(1.0 - distance_to_light / radius, 0.0, 1.0);
    float falloff = pow(normalized, max(u_attenuation, 0.0));
    vec3 direct_radiance = u_color * max(u_intensity, 0.0) * falloff;
    direct_radiance *= filtered_visibility(
        u_illumination,
        v_uv,
        u_has_visibility_mask,
        u_shadow_softness,
        u_shadow_strength,
        u_resolution
    );
    out_color = vec4(encode_radiance(decode_radiance(accumulated.rgb) + direct_radiance), accumulated.a);
}
";
