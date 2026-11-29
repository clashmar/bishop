struct OcclusionUniforms {
    center_radius: vec4<f32>,
    resolution: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> params: OcclusionUniforms;

@group(2) @binding(0)
var t_occluders: texture_2d<f32>;

@group(2) @binding(1)
var s_occluders: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let sample_position = in.position.xy;
    let ray = sample_position - params.center_radius.xy;
    let distance_to_light = length(ray);
    if distance_to_light <= 1.0 || distance_to_light >= params.center_radius.z {
        return vec4<f32>(1.0);
    }
    let endpoint = textureSampleLevel(
        t_occluders,
        s_occluders,
        sample_position / params.resolution.xy,
        0.0,
    );
    if endpoint.a >= 0.5 {
        return vec4<f32>(1.0);
    }

    let step_count = ceil(distance_to_light);
    var step_index = 1.0;
    loop {
        if step_index >= step_count {
            break;
        }
        let ray_position = params.center_radius.xy + ray * (step_index / step_count);
        let blocker = textureSampleLevel(
            t_occluders,
            s_occluders,
            ray_position / params.resolution.xy,
            0.0,
        );
        if blocker.a >= 0.5 {
            return vec4<f32>(0.0);
        }
        step_index += 1.0;
    }

    return vec4<f32>(1.0);
}
