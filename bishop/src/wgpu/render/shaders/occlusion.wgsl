struct OcclusionUniforms {
    source: vec4<f32>,
    shape: vec4<f32>,
    resolution: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> params: OcclusionUniforms;

@group(2) @binding(0)
var t_occluders: texture_2d<f32>;

@group(2) @binding(1)
var s_occluders: sampler;

fn occluder_alpha(position: vec2<f32>) -> f32 {
    let uv = position / max(params.resolution.xy, vec2<f32>(1.0));
    return textureSampleLevel(t_occluders, s_occluders, uv, 0.0).a;
}

fn visible_to_source(sample_position: vec2<f32>, source_position: vec2<f32>, max_distance: f32) -> f32 {
    let ray = sample_position - source_position;
    let distance_to_source = length(ray);
    if distance_to_source <= 1.0 || distance_to_source >= max_distance {
        return 1.0;
    }
    if occluder_alpha(sample_position) >= 0.5 {
        return 1.0;
    }

    let step_count = ceil(distance_to_source);
    var step_index = 1.0;
    loop {
        if step_index >= step_count {
            break;
        }
        let ray_position = source_position + ray * (step_index / step_count);
        if occluder_alpha(ray_position) >= 0.5 {
            return 0.0;
        }
        step_index += 1.0;
    }
    return 1.0;
}

fn area_sample_position(index: u32) -> vec2<f32> {
    let sample_offsets = array<vec2<f32>, 4>(
        vec2<f32>(-0.25, -0.25),
        vec2<f32>(0.25, -0.25),
        vec2<f32>(-0.25, 0.25),
        vec2<f32>(0.25, 0.25),
    );
    let local_offset = sample_offsets[index] * params.shape.xy;
    let rotation_cos = cos(params.shape.z);
    let rotation_sin = sin(params.shape.z);
    let rotated_offset = vec2<f32>(
        local_offset.x * rotation_cos - local_offset.y * rotation_sin,
        local_offset.x * rotation_sin + local_offset.y * rotation_cos,
    );
    return params.source.xy + rotated_offset;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let sample_position = in.position.xy;
    let kind = i32(params.shape.w);
    if kind == 3 {
        let visibility_0 = visible_to_source(sample_position, area_sample_position(0u), params.source.z);
        let visibility_1 = visible_to_source(sample_position, area_sample_position(1u), params.source.z);
        let visibility_2 = visible_to_source(sample_position, area_sample_position(2u), params.source.z);
        let visibility_3 = visible_to_source(sample_position, area_sample_position(3u), params.source.z);
        return vec4<f32>(visibility_0, visibility_1, visibility_2, visibility_3);
    }
    let visibility = visible_to_source(sample_position, params.source.xy, params.source.z);
    return vec4<f32>(visibility);
}
