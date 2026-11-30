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
out vec4 out_color;
vec3 decode_radiance(vec3 encoded) {
    vec3 bounded = min(encoded, vec3(0.999));
    return bounded / max(vec3(1.0) - bounded, vec3(0.001));
}
vec3 encode_radiance(vec3 radiance) {
    vec3 nonnegative = max(radiance, vec3(0.0));
    return nonnegative / (vec3(1.0) + nonnegative);
}
float filtered_visibility(vec2 uv) {
    if (!u_has_visibility_mask) return 1.0;
    vec4 center = texture(u_illumination, uv);
    float center_visibility = center.a;
    if (u_shadow_softness <= 0.0 || center.r >= 0.5) return center_visibility;
    vec2 resolution = max(u_resolution, vec2(1.0));
    float radius = min(u_shadow_softness, length(resolution));
    vec2 disk[24] = vec2[24](
        vec2(0.14433757, 0.0), vec2(-0.18434222, 0.16887257),
        vec2(0.02821653, -0.32151282), vec2(0.23235143, 0.30306129),
        vec2(-0.42639345, -0.075423), vec2(0.4039171, -0.25693899),
        vec2(-0.13510236, 0.50257406), vec2(-0.25765486, -0.49609875),
        vec2(0.55900798, 0.20414882), vec2(-0.58155466, 0.24005731),
        vec2(0.28034777, -0.59908691), vec2(0.20716987, 0.6604902),
        vec2(-0.62441241, -0.36185975), vec2(0.73250683, -0.16103957),
        vec2(-0.44703752, 0.63586486), vec2(-0.10327602, -0.7969739),
        vec2(0.63401345, 0.53434721), vec2(-0.85318337, 0.03528181),
        vec2(0.62233177, -0.61930324), vec2(-0.04163641, 0.90042568),
        vec2(-0.59215068, -0.70959442), vec2(0.93803206, 0.12621089),
        vec2(-0.79479267, 0.55299604), vec2(0.21718307, -0.96540053)
    );
    float visibility_sum = center_visibility;
    float visibility_sample_count = 1.0;
    for (int i = 0; i < 24; i++) {
        vec2 sample_uv = clamp(uv + disk[i] * radius / resolution, vec2(0.0), vec2(1.0));
        vec4 visibility_sample = texture(u_illumination, sample_uv);
        if (visibility_sample.r < 0.5) {
            visibility_sum += visibility_sample.a;
            visibility_sample_count += 1.0;
        }
    }
    return visibility_sum / visibility_sample_count;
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
    float visibility = filtered_visibility(v_uv);
    vec3 direct_radiance = u_color * max(u_intensity, 0.0) * falloff * visibility;
    out_color = vec4(encode_radiance(decode_radiance(accumulated.rgb) + direct_radiance), accumulated.a);
}
";
