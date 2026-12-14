struct DirectionalLightUniforms {
    color_intensity: vec4<f32>,
    visibility: vec4<f32>,
    resolution: vec4<f32>,
    shadow: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> params: DirectionalLightUniforms;

@group(2) @binding(0)
var t_scene: texture_2d<f32>;

@group(2) @binding(1)
var s_scene: sampler;

@group(2) @binding(2)
var t_illumination: texture_2d<f32>;

@group(2) @binding(3)
var s_illumination: sampler;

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
    let accumulated = textureSample(t_scene, s_scene, in.uv);
    let visibility = filtered_visibility(
        t_illumination,
        s_illumination,
        in.uv,
        params.visibility.x > 0.5,
        params.shadow.x,
        params.shadow.y,
        params.resolution.xy,
    );
    let direct_radiance = params.color_intensity.rgb * params.color_intensity.a * visibility;
    return vec4<f32>(encode_radiance(decode_radiance(accumulated.rgb) + direct_radiance), accumulated.a);
}
