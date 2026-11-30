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

fn filtered_visibility(uv: vec2<f32>) -> f32 {
    if params.settings.w <= 0.5 {
        return 1.0;
    }
    let center = textureSampleLevel(t_occluders, s_occluders, uv, 0.0);
    let center_visibility = center.a;
    if params.shadow.x <= 0.0 || center.r >= 0.5 {
        return center_visibility;
    }
    let resolution = max(params.resolution.xy, vec2<f32>(1.0));
    let radius = min(params.shadow.x, length(resolution));
    let disk = array<vec2<f32>, 24>(
        vec2<f32>(0.14433757, 0.0), vec2<f32>(-0.18434222, 0.16887257),
        vec2<f32>(0.02821653, -0.32151282), vec2<f32>(0.23235143, 0.30306129),
        vec2<f32>(-0.42639345, -0.075423), vec2<f32>(0.4039171, -0.25693899),
        vec2<f32>(-0.13510236, 0.50257406), vec2<f32>(-0.25765486, -0.49609875),
        vec2<f32>(0.55900798, 0.20414882), vec2<f32>(-0.58155466, 0.24005731),
        vec2<f32>(0.28034777, -0.59908691), vec2<f32>(0.20716987, 0.6604902),
        vec2<f32>(-0.62441241, -0.36185975), vec2<f32>(0.73250683, -0.16103957),
        vec2<f32>(-0.44703752, 0.63586486), vec2<f32>(-0.10327602, -0.7969739),
        vec2<f32>(0.63401345, 0.53434721), vec2<f32>(-0.85318337, 0.03528181),
        vec2<f32>(0.62233177, -0.61930324), vec2<f32>(-0.04163641, 0.90042568),
        vec2<f32>(-0.59215068, -0.70959442), vec2<f32>(0.93803206, 0.12621089),
        vec2<f32>(-0.79479267, 0.55299604), vec2<f32>(0.21718307, -0.96540053),
    );
    var visibility_sum = center_visibility;
    var visibility_sample_count = 1.0;
    for (var i = 0u; i < 24u; i += 1u) {
        let sample_uv = clamp(uv + disk[i] * radius / resolution, vec2<f32>(0.0), vec2<f32>(1.0));
        let sample = textureSampleLevel(t_occluders, s_occluders, sample_uv, 0.0);
        if sample.r < 0.5 {
            visibility_sum += sample.a;
            visibility_sample_count += 1.0;
        }
    }
    return visibility_sum / visibility_sample_count;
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
    let visibility = filtered_visibility(in.uv);
    let direct_radiance = params.color_intensity.rgb
        * max(params.color_intensity.w, 0.0)
        * radial_falloff
        * cone
        * visibility;
    let combined = decode_radiance(accumulated.rgb) + direct_radiance;
    return vec4<f32>(encode_radiance(combined), accumulated.a);
}
