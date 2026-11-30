use super::FULLSCREEN_QUAD_CAMERA_SIZE;
use std::path::Path;

#[test]
fn normalized_quad_camera_maps_its_unit_square_across_clip_space() {
    let projection = glam::Mat4::orthographic_rh(
        0.0,
        FULLSCREEN_QUAD_CAMERA_SIZE.0,
        FULLSCREEN_QUAD_CAMERA_SIZE.1,
        0.0,
        -1.0,
        1.0,
    );
    let top_left = projection.project_point3(glam::Vec3::ZERO);
    let bottom_right = projection.project_point3(glam::Vec3::ONE);

    assert_eq!((top_left.x, top_left.y), (-1.0, 1.0));
    assert_eq!((bottom_right.x, bottom_right.y), (1.0, -1.0));
}

#[test]
fn lighting_shader_sources_define_shared_vertex_output_once() {
    let vertex = include_str!("../shaders/vertex.wgsl");
    for fragment in [
        include_str!("../shaders/room_ambient.wgsl"),
        include_str!("../shaders/point_light.wgsl"),
        include_str!("../shaders/spot_light.wgsl"),
        include_str!("../shaders/area_light.wgsl"),
        include_str!("../shaders/occlusion.wgsl"),
        include_str!("../shaders/emission.wgsl"),
        include_str!("../shaders/room_lighting_composite.wgsl"),
    ] {
        let source = format!("{vertex}\n{fragment}");
        assert_eq!(source.matches("struct VertexOutput {").count(), 1);
    }
}

#[test]
fn occlusion_shader_emits_bounded_hard_visibility_from_binary_alpha() {
    let occlusion = include_str!("../shaders/occlusion.wgsl");
    let point_light = include_str!("../shaders/point_light.wgsl");

    assert!(occlusion.contains("distance_to_source >= max_distance"));
    assert!(occlusion.contains("occluder_alpha(sample_position) >= 0.5"));
    assert!(point_light.contains("textureSampleLevel(t_occluders, s_occluders, in.uv, 0.0).a"));
    assert!(point_light.contains("* visibility"));
}

#[test]
fn emission_shader_adds_source_and_normalized_halo_without_resampling_illumination() {
    let wgsl = include_str!("../shaders/emission.wgsl");

    assert!(wgsl.contains("let accumulated = textureSample(t_illumination, s_illumination, in.uv);"));
    assert!(wgsl.contains("weighted_alpha / 16.0"));
    assert!(wgsl.contains("(source_alpha + halo_alpha)"));
    assert!(wgsl.contains("if spread <= 0.0"));
    assert!(wgsl.contains("quantize_mask_position"));
}

#[test]
fn pixel_light_quantizes_falloff_in_target_pixels_without_quantizing_scene_sampling() {
    let wgsl = include_str!("../shaders/point_light.wgsl");
    let webgl = include_str!("../../../web/lighting/point.rs");

    assert!(wgsl.contains("let accumulated = textureSample(t_scene, s_scene, in.uv);"));
    assert!(wgsl.contains("var sample_position = in.position.xy;"));
    assert!(!wgsl.contains("in.uv * resolution"));
    assert!(wgsl.contains("let grid_position = sample_position - params.pixel_grid_origin.xy;"));
    assert!(wgsl.contains("let pixel = floor(grid_position / pixel_size)"));
    assert!(webgl.contains("vec4 accumulated = texture(u_scene, v_uv);"));
    assert!(webgl.contains("vec2 grid_position = pixel_position - u_pixel_grid_origin;"));
    assert!(webgl.contains("vec2 pixel = floor(grid_position / pixel_size)"));
}

#[test]
fn light_pass_spot_source_applies_cone_and_radial_falloff_on_both_backends() {
    let wgsl = backend_source("wgpu/render/shaders/spot_light.wgsl");
    let webgl = backend_source("web/lighting/spot.rs");

    assert!(wgsl.contains("inner_angle"));
    assert!(wgsl.contains("outer_angle"));
    assert!(wgsl.contains("smoothstep"));
    assert!(webgl.contains("u_inner_angle"));
    assert!(webgl.contains("u_outer_angle"));
    assert!(webgl.contains("smoothstep"));
}

#[test]
fn beam_light_sources_shade_opaque_pixels_without_normal_map_inputs() {
    let wgsl = backend_source("wgpu/render/shaders/spot_light.wgsl");
    let webgl = backend_source("web/lighting/spot.rs");

    assert!(wgsl.contains("let direct_radiance = params.color_intensity.rgb"));
    assert!(wgsl.contains("* radial_falloff"));
    assert!(wgsl.contains("* cone"));
    assert!(webgl.contains("vec3 direct_radiance = u_color * max(u_intensity, 0.0)"));
    assert!(webgl.contains("* radial_falloff"));
    assert!(webgl.contains("* cone"));
    assert!(!wgsl.contains("surface_normal"));
    assert!(!wgsl.contains("accumulated.a >"));
    assert!(!webgl.contains("surface_normal"));
    assert!(!webgl.contains("accumulated.a >"));
}

#[test]
fn area_light_uses_continuous_rectangle_radiance_and_area_visibility() {
    let wgsl = backend_source("wgpu/render/shaders/area_light.wgsl");
    let webgl = backend_source("web/lighting/area.rs");

    assert!(wgsl.contains("fn distance_to_rectangle(sample_position: vec2<f32>) -> f32"));
    assert!(wgsl.contains("let distance_to_source = distance_to_rectangle(sample_position);"));
    assert!(wgsl.contains("abs(local_position) - half_size"));
    assert!(wgsl.contains("length(max(rectangle_offset, vec2<f32>(0.0)))"));
    assert!(!wgsl.contains("sample_offsets"));
    assert!(wgsl.contains("(mask.x + mask.y + mask.z + mask.w) * 0.25"));

    assert!(webgl.contains("float distance_to_rectangle(vec2 pixel_position)"));
    assert!(webgl.contains("float distance_to_source = distance_to_rectangle(pixel_position);"));
    assert!(webgl.contains("abs(local_position) - half_size"));
    assert!(webgl.contains("length(max(rectangle_offset, vec2(0.0)))"));
    assert!(!webgl.contains("SAMPLE_OFFSETS"));
    assert!(webgl.contains("(visibility.r + visibility.g + visibility.b + visibility.a) * 0.25"));

    let wgsl_visibility = backend_source("wgpu/render/shaders/occlusion.wgsl");
    let webgl_visibility = backend_source("web/lighting/occlusion.rs");
    assert!(wgsl_visibility.contains("area_sample_position(3u)"));
    assert!(webgl_visibility.contains("area_sample_position(3)"));
    assert!(wgsl.contains("accumulated.a"));
    assert!(webgl.contains("accumulated.a"));
}

fn backend_source(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("failed to read backend source {}: {error}", path.display());
    })
}
