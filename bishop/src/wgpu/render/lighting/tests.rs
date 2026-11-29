use super::FULLSCREEN_QUAD_CAMERA_SIZE;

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

    assert!(occlusion.contains("distance_to_light >= params.center_radius.z"));
    assert!(occlusion.contains("blocker.a >= 0.5"));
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
    let webgl = include_str!("../../../web/lighting/mod.rs");

    assert!(wgsl.contains("let accumulated = textureSample(t_scene, s_scene, in.uv);"));
    assert!(wgsl.contains("var sample_position = in.position.xy;"));
    assert!(!wgsl.contains("in.uv * resolution"));
    assert!(wgsl.contains("let grid_position = sample_position - params.pixel_grid_origin.xy;"));
    assert!(wgsl.contains("let pixel = floor(grid_position / pixel_size)"));
    assert!(webgl.contains("vec4 accumulated = texture(u_scene, v_uv);"));
    assert!(webgl.contains("vec2 grid_position = pixel_position - u_pixel_grid_origin;"));
    assert!(webgl.contains("vec2 pixel = floor(grid_position / pixel_size)"));
}
