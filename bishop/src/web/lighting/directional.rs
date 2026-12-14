pub(super) const FRAGMENT_SHADER: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_illumination;
uniform bool u_has_visibility_mask;
uniform vec2 u_resolution;
uniform vec3 u_color;
uniform float u_intensity;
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
void main() {
    vec4 accumulated = texture(u_scene, v_uv);
    float visibility = filtered_visibility(
        u_illumination,
        v_uv,
        u_has_visibility_mask,
        u_shadow_softness,
        u_shadow_strength,
        u_resolution
    );
    vec3 direct_radiance = u_color * max(u_intensity, 0.0) * visibility;
    out_color = vec4(encode_radiance(decode_radiance(accumulated.rgb) + direct_radiance), accumulated.a);
}
";
