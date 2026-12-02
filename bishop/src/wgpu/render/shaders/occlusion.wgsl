struct OcclusionUniforms {
    source: vec4<f32>,
    shape: vec4<f32>,
    direction_angles: vec4<f32>,
    occluder_bounds: vec4<f32>,
    pixel_grid_padding: vec4<f32>,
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

fn segment_intersects_occluder_bounds(
    start_position: vec2<f32>,
    end_position: vec2<f32>,
) -> bool {
    let raw_bounds_min = params.occluder_bounds.xy;
    let raw_bounds_max = params.occluder_bounds.zw;
    if raw_bounds_max.x <= raw_bounds_min.x || raw_bounds_max.y <= raw_bounds_min.y {
        return false;
    }
    let bounds_min = raw_bounds_min - vec2<f32>(1.0);
    let bounds_max = raw_bounds_max + vec2<f32>(1.0);
    let direction = end_position - start_position;
    var entry = 0.0;
    var exit = 1.0;
    if abs(direction.x) <= 0.0001 {
        if start_position.x < bounds_min.x || start_position.x > bounds_max.x {
            return false;
        }
    } else {
        let first = (bounds_min.x - start_position.x) / direction.x;
        let second = (bounds_max.x - start_position.x) / direction.x;
        entry = max(entry, min(first, second));
        exit = min(exit, max(first, second));
    }
    if entry > exit {
        return false;
    }
    if abs(direction.y) <= 0.0001 {
        if start_position.y < bounds_min.y || start_position.y > bounds_max.y {
            return false;
        }
    } else {
        let first = (bounds_min.y - start_position.y) / direction.y;
        let second = (bounds_max.y - start_position.y) / direction.y;
        entry = max(entry, min(first, second));
        exit = min(exit, max(first, second));
    }
    return entry <= exit;
}

fn visible_to_source(sample_position: vec2<f32>, source_position: vec2<f32>, max_distance: f32) -> f32 {
    let ray = sample_position - source_position;
    let distance_to_source = length(ray);
    if distance_to_source <= 1.0 || distance_to_source >= max_distance {
        return 1.0;
    }
    if !segment_intersects_occluder_bounds(source_position, sample_position) {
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

fn visible_to_directional(sample_position: vec2<f32>, direction: vec2<f32>) -> f32 {
    if occluder_alpha(sample_position) >= 0.5 {
        return 1.0;
    }
    let ray = -normalize(direction);
    let to_edge_x = select(
        (params.resolution.x - sample_position.x) / max(ray.x, 0.0001),
        -sample_position.x / min(ray.x, -0.0001),
        ray.x < 0.0,
    );
    let to_edge_y = select(
        (params.resolution.y - sample_position.y) / max(ray.y, 0.0001),
        -sample_position.y / min(ray.y, -0.0001),
        ray.y < 0.0,
    );
    var distance_to_edge = params.resolution.x + params.resolution.y;
    if abs(ray.x) > 0.0001 {
        distance_to_edge = min(distance_to_edge, max(to_edge_x, 0.0));
    }
    if abs(ray.y) > 0.0001 {
        distance_to_edge = min(distance_to_edge, max(to_edge_y, 0.0));
    }
    let edge_position = sample_position + ray * distance_to_edge;
    if !segment_intersects_occluder_bounds(sample_position, edge_position) {
        return 1.0;
    }
    let step_count = ceil(distance_to_edge);
    var step_index = 1.0;
    loop {
        if step_index >= step_count {
            break;
        }
        let ray_position = sample_position + ray * step_index;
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

fn distance_to_area_rectangle(position: vec2<f32>) -> f32 {
    let rotation_cos = cos(params.shape.z);
    let rotation_sin = sin(params.shape.z);
    let offset = position - params.source.xy;
    let local_position = vec2<f32>(
        offset.x * rotation_cos + offset.y * rotation_sin,
        -offset.x * rotation_sin + offset.y * rotation_cos,
    );
    let rectangle_offset = abs(local_position) - max(params.shape.xy, vec2<f32>(0.0)) * 0.5;
    return length(max(rectangle_offset, vec2<f32>(0.0)));
}

fn outside_light_bounds(sample_position: vec2<f32>) -> bool {
    let kind = i32(params.shape.w);
    if kind == 2 {
        return false;
    }
    let pixel_grid_padding = params.pixel_grid_padding.x;
    var distance_to_source = distance(sample_position, params.source.xy);
    if kind == 3 {
        distance_to_source = distance_to_area_rectangle(sample_position);
    }
    if distance_to_source > params.source.z + pixel_grid_padding {
        return true;
    }
    if kind == 1 {
        let from_source = sample_position - params.source.xy;
        let distance = length(from_source);
        let direction = normalize(params.direction_angles.xy);
        if distance <= pixel_grid_padding {
            return false;
        }
        let cosine = select(1.0, dot(normalize(from_source), direction), distance > 0.0001);
        let angular_padding = asin(clamp(pixel_grid_padding / distance, 0.0, 1.0));
        let inner_angle = params.direction_angles.z;
        let outer_angle = select(
            params.direction_angles.w,
            inner_angle,
            params.direction_angles.w <= inner_angle,
        );
        return cosine < cos(outer_angle * 0.5 + angular_padding);
    }
    return false;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let sample_position = in.position.xy;
    if outside_light_bounds(sample_position) {
        return vec4<f32>(0.0, 1.0, 1.0, 1.0);
    }
    let coverage = select(0.0, 1.0, occluder_alpha(sample_position) >= 0.5);
    let kind = i32(params.shape.w);
    if kind == 2 {
        let visibility = visible_to_directional(sample_position, params.direction_angles.xy);
        return vec4<f32>(coverage, visibility, visibility, visibility);
    }
    if kind == 3 {
        let visibility_0 = visible_to_source(sample_position, area_sample_position(0u), params.source.z);
        let visibility_1 = visible_to_source(sample_position, area_sample_position(1u), params.source.z);
        let visibility_2 = visible_to_source(sample_position, area_sample_position(2u), params.source.z);
        let visibility_3 = visible_to_source(sample_position, area_sample_position(3u), params.source.z);
        let visibility = (visibility_0 + visibility_1 + visibility_2 + visibility_3) * 0.25;
        return vec4<f32>(coverage, visibility, visibility, visibility);
    }
    let visibility = visible_to_source(sample_position, params.source.xy, params.source.z);
    return vec4<f32>(coverage, visibility, visibility, visibility);
}
