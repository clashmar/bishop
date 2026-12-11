struct AreaLightUniforms {
    color_intensity: vec4<f32>,
    settings: vec4<f32>,
    geometry_center_size: vec4<f32>,
    geometry_rotation_range: vec4<f32>,
    resolution: vec4<f32>,
    pixel_grid_origin: vec4<f32>,
    shadow: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> params: AreaLightUniforms;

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

fn distance_to_rectangle(sample_position: vec2<f32>) -> f32 {
    let rotation = params.geometry_rotation_range.x;
    let rotation_cos = cos(rotation);
    let rotation_sin = sin(rotation);
    let offset = sample_position - params.geometry_center_size.xy;
    let local_position = vec2<f32>(
        offset.x * rotation_cos + offset.y * rotation_sin,
        -offset.x * rotation_sin + offset.y * rotation_cos,
    );
    let half_size = max(params.geometry_center_size.zw, vec2<f32>(0.0)) * 0.5;
    let rectangle_offset = abs(local_position) - half_size;
    return length(max(rectangle_offset, vec2<f32>(0.0)));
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

    let distance_to_source = distance_to_rectangle(sample_position);
    if distance_to_source > params.geometry_rotation_range.y {
        return accumulated;
    }
    let normalized = clamp(
        1.0 - distance_to_source / max(params.geometry_rotation_range.y, 0.0001),
        0.0,
        1.0,
    );
    let falloff = pow(normalized, max(params.settings.x, 0.0));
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
        * falloff
        * visibility;
    let combined = decode_radiance(accumulated.rgb) + direct_radiance;
    return vec4<f32>(encode_radiance(combined), accumulated.a);
}
