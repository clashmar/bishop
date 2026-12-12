struct SpotLightUniforms {
    color_intensity: vec4<f32>,
    settings: vec4<f32>,
    geometry_origin_range: vec4<f32>,
    geometry_direction_angles: vec4<f32>,
    resolution: vec4<f32>,
    pixel_grid_origin: vec4<f32>,
    shadow: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> params: SpotLightUniforms;

@group(2) @binding(0)
var t_scene: texture_2d<f32>;

@group(2) @binding(1)
var s_scene: sampler;

@group(2) @binding(2)
var t_occluders: texture_2d<f32>;

@group(2) @binding(3)
var s_occluders: sampler;

fn decode_radiance(encoded: vec3<f32>) -> vec3<f32> {
    let bounded = min(encoded, vec3<f32>(0.999));
    return bounded / max(vec3<f32>(1.0) - bounded, vec3<f32>(0.001));
}

fn encode_radiance(radiance: vec3<f32>) -> vec3<f32> {
    let nonnegative = max(radiance, vec3<f32>(0.0));
    return nonnegative / (vec3<f32>(1.0) + nonnegative);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let resolution = max(params.resolution.xy, vec2<f32>(1.0));
    let accumulated = textureSample(t_scene, s_scene, in.uv);
    var sample_position = in.position.xy;
    if params.settings.z > 0.5 {
        let pixel_size = max(params.settings.y, 1.0);
        let grid_position = sample_position - params.pixel_grid_origin.xy;
        let pixel = floor(grid_position / pixel_size) * pixel_size
            + vec2<f32>(pixel_size * 0.5) + params.pixel_grid_origin.xy;
        sample_position = clamp(pixel, vec2<f32>(0.5), resolution - vec2<f32>(0.5));
    }
    let origin = params.geometry_origin_range.xy;
    let from_light = sample_position - origin;
    let distance_to_light = length(from_light);
    let normalized = clamp(
        1.0 - distance_to_light / max(params.geometry_origin_range.z, 0.0001),
        0.0,
        1.0,
    );
    let radial_falloff = pow(normalized, max(params.settings.x, 0.0));
    let direction = normalize(params.geometry_direction_angles.xy);
    let cosine = select(1.0, dot(normalize(from_light), direction), distance_to_light > 0.0001);
    let inner_angle = params.geometry_direction_angles.z;
    let outer_angle = params.geometry_direction_angles.w;
    let smooth_cone = smoothstep(cos(outer_angle * 0.5), cos(inner_angle * 0.5), cosine);
    let hard_cone = select(0.0, 1.0, cosine >= cos(inner_angle * 0.5));
    let cone = select(smooth_cone, hard_cone, outer_angle <= inner_angle);
    if distance_to_light > params.geometry_origin_range.z || cone <= 0.0 {
        return accumulated;
    }
    let visibility = filtered_visibility(
        t_occluders,
        s_occluders,
        in.uv,
        params.settings.w > 0.5,
        params.shadow.x,
        params.shadow.y,
        params.resolution.xy,
    );
    let direct_radiance = params.color_intensity.rgb
        * max(params.color_intensity.w, 0.0)
        * radial_falloff
        * cone
        * visibility;
    let combined = decode_radiance(accumulated.rgb) + direct_radiance;
    return vec4<f32>(encode_radiance(combined), accumulated.a);
}
