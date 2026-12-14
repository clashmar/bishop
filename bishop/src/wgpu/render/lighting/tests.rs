use super::FULLSCREEN_QUAD_CAMERA_SIZE;
use std::path::Path;

fn normalize_line_endings(source: &str) -> String {
    source.replace("\r\n", "\n")
}

#[test]
fn shader_source_line_endings_normalize_crlf() {
    assert_eq!(normalize_line_endings("first\r\nsecond\r\n"), "first\nsecond\n");
}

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
        include_str!("../shaders/directional_light.wgsl"),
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
    assert!(appears_before(
        occlusion,
        "if !segment_intersects_occluder_bounds(source_position, sample_position)",
        "let receiver_is_covered = occluder_alpha(sample_position) >= 0.5;",
    ));
    assert!(occlusion.contains("occluder_alpha(sample_position) >= 0.5"));
    assert!(occlusion.contains("params.pixel_grid_padding.x"));
    assert!(occlusion.contains("params.source.z + pixel_grid_padding"));
    assert!(occlusion.contains("distance_to_area_rectangle(sample_position)"));
    assert!(occlusion.contains("asin(clamp(pixel_grid_padding / distance, 0.0, 1.0))"));
    assert!(occlusion.contains("cos(outer_angle * 0.5 + angular_padding)"));
    assert!(appears_before(
        occlusion,
        "let coverage = select(0.0, 1.0, occluder_alpha(sample_position) >= 0.5);",
        "if outside_light_bounds(sample_position)",
    ));
    let webgl_occlusion = backend_source("web/lighting/occlusion.rs");
    assert!(webgl_occlusion.contains("u_pixel_grid_padding"));
    assert!(webgl_occlusion.contains("u_source.z + u_pixel_grid_padding"));
    assert!(webgl_occlusion.contains("distance_to_area_rectangle(sample_position)"));
    assert!(webgl_occlusion.contains("asin(clamp(u_pixel_grid_padding / distance_to_light, 0.0, 1.0))"));
    assert!(webgl_occlusion.contains("cos(outer_angle * 0.5 + angular_padding)"));
    assert!(appears_before(
        &webgl_occlusion,
        "if (!segment_intersects_occluder_bounds(source_position, sample_position))",
        "bool receiver_is_covered = occluder_alpha(sample_position) >= 0.5;",
    ));
    assert!(appears_before(
        &webgl_occlusion,
        "float coverage = step(0.5, occluder_alpha(sample_position));",
        "if (outside_light_bounds(sample_position))",
    ));
    assert!(occlusion.contains("let coverage = select(0.0, 1.0, occluder_alpha(sample_position) >= 0.5);"));
    assert!(occlusion.contains("return vec4<f32>(combined_coverage, visibility, visibility, visibility);"));
    assert!(point_light.contains("let visibility = filtered_visibility("));
    assert!(point_light.contains("params.settings.w > 0.5"));
    assert!(point_light.contains("params.shadow.x"));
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
    assert!(appears_before(
        &wgsl,
        "if distance_to_light > params.geometry_origin_range.z || cone <= 0.0",
        "let visibility = filtered_visibility(",
    ));
    assert!(webgl.contains("u_inner_angle"));
    assert!(webgl.contains("u_outer_angle"));
    assert!(webgl.contains("smoothstep"));
    assert!(appears_before(
        &webgl,
        "if (distance_to_light > u_range || cone <= 0.0)",
        "float visibility = filtered_visibility(",
    ));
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
fn directional_light_is_uniform_and_casts_target_bounded_parallel_shadows_on_both_backends() {
    let wgsl_direct = backend_source("wgpu/render/shaders/directional_light.wgsl");
    let webgl_direct = backend_source("web/lighting/directional.rs");
    let wgsl_occlusion = normalize_line_endings(include_str!("../shaders/occlusion.wgsl"));
    let webgl_occlusion = normalize_line_endings(&backend_source("web/lighting/occlusion.rs"));

    assert!(wgsl_direct.contains("params.color_intensity.rgb * params.color_intensity.a * visibility"));
    assert!(!wgsl_direct.contains("radial_falloff"));
    assert!(!wgsl_direct.contains("geometry_origin_range"));
    assert!(webgl_direct.contains("u_color * max(u_intensity, 0.0) * visibility"));
    assert!(!webgl_direct.contains("radial_falloff"));
    assert!(!webgl_direct.contains("u_origin"));
    assert!(wgsl_occlusion.contains("fn visible_to_directional"));
    assert!(wgsl_occlusion.contains("let ray = -normalize(direction)"));
    assert!(wgsl_occlusion.contains("if kind == 2 {\n        return false;"));
    assert!(wgsl_occlusion.contains("segment_intersects_occluder_bounds(sample_position, edge_position)"));
    assert!(webgl_occlusion.contains("float visible_to_directional"));
    assert!(webgl_occlusion.contains("vec2 ray = -normalize(direction)"));
    assert!(webgl_occlusion.contains("if (kind == 2) {\n        return false;"));
    assert!(webgl_occlusion.contains("segment_intersects_occluder_bounds(sample_position, edge_position)"));
}

#[test]
fn directional_visibility_tracks_contiguous_depth_for_enabled_self_receivers() {
    let wgsl = include_str!("../shaders/occlusion.wgsl");
    let webgl = backend_source("web/lighting/occlusion.rs");
    let wgsl_directional = wgsl
        .split_once("fn visible_to_directional(")
        .map(|(_, body)| body)
        .unwrap_or_default();
    let webgl_directional = webgl
        .split_once("float visible_to_directional(")
        .map(|(_, body)| body)
        .unwrap_or_default();

    assert!(appears_before(
        wgsl_directional,
        "if receiver_is_covered && params.shadow_fade.z < 0.5",
        "let ray = -normalize(direction)",
    ));
    assert!(wgsl_directional.contains("var has_left_receiver_coverage = !receiver_is_covered;"));
    assert!(wgsl_directional.contains("contiguous_coverage_distance += 1.0;"));
    assert!(appears_before(
        webgl_directional,
        "if (receiver_is_covered && u_self_shadow < 0.5)",
        "vec2 ray = -normalize(direction)",
    ));
    assert!(webgl_directional.contains("bool has_left_receiver_coverage = !receiver_is_covered;"));
    assert!(webgl_directional.contains("contiguous_coverage_distance += 1.0;"));
}

#[test]
fn visibility_shaders_depth_weight_contiguous_self_shadowing_on_both_backends() {
    let wgsl = backend_source("wgpu/render/shaders/occlusion.wgsl");
    let webgl = backend_source("web/lighting/occlusion.rs");

    for source in [wgsl.as_str(), webgl.as_str()] {
        assert!(source.contains("contiguous_coverage_distance"));
        assert!(source.contains("self_shadow_depth"));
        assert!(source.contains("smoothstep"));
    }
}

#[test]
fn soft_shadow_shaders_preserve_occluders_while_filtering_edges() {
    for (wgsl_path, webgl_path) in [
        ("wgpu/render/shaders/point_light.wgsl", "web/lighting/point.rs"),
        ("wgpu/render/shaders/spot_light.wgsl", "web/lighting/spot.rs"),
        ("wgpu/render/shaders/area_light.wgsl", "web/lighting/area.rs"),
    ] {
        let wgsl = backend_source(wgsl_path);
        let webgl = backend_source(webgl_path);

        assert!(wgsl.contains("filtered_visibility("), "{wgsl_path}");
        assert!(!wgsl.contains("fn filtered_visibility("), "{wgsl_path}");
        assert!(!wgsl.contains("let disk = array<vec2<f32>, 24>"), "{wgsl_path}");
        assert!(webgl.contains("filtered_visibility("), "{webgl_path}");
        assert!(!webgl.contains("float filtered_visibility("), "{webgl_path}");
        assert!(!webgl.contains("vec2 disk[24]"), "{webgl_path}");
    }

    let wgsl_filter = backend_source("wgpu/render/shaders/soft_shadow_visibility.wgsl");
    let webgl_filter = backend_source("web/lighting/soft_shadow_visibility.glsl");
    assert!(wgsl_filter.contains("fn filtered_visibility("));
    assert!(wgsl_filter.contains("SOFT_SHADOW_DISK: array<vec2<f32>, 48>"));
    assert!(wgsl_filter.contains("center.r >= 0.5"));
    assert!(wgsl_filter.contains("center_visibility >= 1.0"));
    assert!(wgsl_filter.contains("if sample.r < 0.5"));
    assert!(wgsl_filter.contains("i < 48u"));
    assert!(webgl_filter.contains("float filtered_visibility("));
    assert!(webgl_filter.contains("const vec2 SOFT_SHADOW_DISK[48]"));
    assert!(webgl_filter.contains("center.r >= 0.5"));
    assert!(webgl_filter.contains("center_visibility >= 1.0"));
    assert!(webgl_filter.contains("if (visibility_sample.r < 0.5)"));
    assert!(webgl_filter.contains("i < 48"));
    let webgl_program = backend_source("web/lighting/program.rs");
    assert!(webgl_program.contains("add_shared_visibility_shader(fragment_source, kind)?"));
    assert!(webgl_program.contains("include_str!(\"soft_shadow_visibility.glsl\")"));
    let wgpu_lighting = backend_source("wgpu/render/lighting/mod.rs");
    assert!(wgpu_lighting.contains("SOFT_SHADOW_VISIBILITY: &str"));

    let point_wgsl = backend_source("wgpu/render/shaders/point_light.wgsl");
    let point_webgl = backend_source("web/lighting/point.rs");
    assert!(appears_before(
        &point_wgsl,
        "if radius <= 0.0 || distance_to_light > radius",
        "let visibility = filtered_visibility(",
    ));
    assert!(appears_before(
        &point_webgl,
        "if (distance_to_light > radius)",
        "direct_radiance *= filtered_visibility(",
    ));

    let area_wgsl = backend_source("wgpu/render/shaders/area_light.wgsl");
    let area_webgl = backend_source("web/lighting/area.rs");
    assert!(appears_before(
        &area_wgsl,
        "if distance_to_source > params.geometry_rotation_range.y",
        "let visibility = filtered_visibility(",
    ));
    assert!(appears_before(
        &area_webgl,
        "if (distance_to_source > u_range)",
        "float visibility = filtered_visibility(",
    ));
}

#[test]
fn soft_shadow_shaders_apply_strength_and_use_a_dense_bounded_filter() {
    let wgsl = backend_source("wgpu/render/shaders/soft_shadow_visibility.wgsl");
    let webgl = backend_source("web/lighting/soft_shadow_visibility.glsl");

    assert!(wgsl.contains("SOFT_SHADOW_DISK: array<vec2<f32>, 48>"));
    assert!(wgsl.contains("i < 48u"));
    assert!(wgsl.contains("mix(1.0, filtered, shadow_strength)"));
    assert!(wgsl.contains("shadow_strength: f32"));
    assert!(webgl.contains("const vec2 SOFT_SHADOW_DISK[48]"));
    assert!(webgl.contains("i < 48"));
    assert!(webgl.contains("mix(1.0, filtered, shadow_strength)"));
    assert!(webgl.contains("float shadow_strength"));
    assert!(wgsl.contains("center.r >= 0.5"));
    assert!(webgl.contains("center.r >= 0.5"));
    assert!(wgsl.contains("center_visibility >= 1.0"));
    assert!(webgl.contains("center_visibility >= 1.0"));
}

#[test]
fn visibility_shaders_apply_linear_fade_strength_over_the_shadow_reach() {
    let wgsl = backend_source("wgpu/render/shaders/occlusion.wgsl");
    let webgl = backend_source("web/lighting/occlusion.rs");

    assert!(wgsl.contains("fn apply_occluder_transmission("));
    assert!(wgsl.contains("shadow_reach: f32,"));
    assert!(wgsl.contains("fn distance_to_target_edge("));
    assert!(wgsl.contains("let fade_strength = clamp(params.shadow_fade.x, 0.0, 1.0);"));
    assert!(wgsl.contains("let distance_fraction = clamp(blocker_distance / max(shadow_reach, 1.0), 0.0, 1.0);"));
    assert!(wgsl.contains("let fade_amount = distance_fraction * fade_strength;"));
    assert!(wgsl.contains("return previous_visibility * mix(transmitted_visibility, 1.0, fade_amount);"));
    assert!(wgsl.contains("var step_index = step_count - 1.0"));
    assert!(wgsl.contains("distance_to_source * (1.0 - step_index / step_count)"));
    assert!(wgsl.contains("let shadow_direction = normalize(ray);"));
    assert!(wgsl.contains("max_distance - distance(source_position, ray_position),"));
    assert!(wgsl.contains("distance_to_target_edge(ray_position, shadow_direction),"));
    assert!(wgsl.contains("apply_occluder_transmission(previous_visibility, blocker_distance, shadow_reach)"));
    assert!(wgsl.contains("let shadow_reach = distance_to_target_edge(blocker_position, -ray);"));
    assert!(wgsl.contains("apply_occluder_transmission(previous_visibility, step_index, shadow_reach)"));
    assert!(webgl.contains("float distance_to_target_edge(vec2 position, vec2 direction)"));
    assert!(webgl.contains("float fade_strength = clamp(u_shadow_fade_strength, 0.0, 1.0);"));
    assert!(webgl.contains("float occlusion_amount = clamp(u_occlusion, 0.0, 1.0);"));
    assert!(webgl.contains("clamp(blocker_distance / max(shadow_reach, 1.0), 0.0, 1.0)"));
    assert!(webgl.contains("float fade_amount = distance_fraction * fade_strength;"));
    assert!(webgl.contains("previous_visibility * mix(transmitted_visibility, 1.0, fade_amount)"));
    assert!(webgl.contains("step_count - 1.0; step_index >= 1.0"));
    assert!(webgl.contains("distance_to_light * (1.0 - step_index / step_count)"));
    assert!(webgl.contains("vec2 shadow_direction = normalize(ray);"));
    assert!(webgl.contains("max_distance - distance(source_position, ray_position),"));
    assert!(webgl.contains("distance_to_target_edge(ray_position, shadow_direction)"));
    assert!(webgl.contains("apply_occluder_transmission(previous_visibility, blocker_distance, shadow_reach)"));
    assert!(webgl.contains("float shadow_reach = distance_to_target_edge(blocker_position, -ray);"));
    assert!(webgl.contains("apply_occluder_transmission(previous_visibility, step_index, shadow_reach)"));
    assert!(wgsl.contains("(visibility_0 + visibility_1 + visibility_2 + visibility_3) * 0.25"));
    assert!(webgl.contains("(visibility_0 + visibility_1 + visibility_2 + visibility_3) * 0.25"));
}

#[test]
fn visibility_shaders_multiply_per_occluder_transmission_and_keep_coverage_separate() {
    let wgsl = backend_source("wgpu/render/shaders/occlusion.wgsl");
    let webgl = backend_source("web/lighting/occlusion.rs");

    assert!(wgsl.contains("fn apply_occluder_transmission("));
    assert!(wgsl.contains("let previous = textureSampleLevel(t_scene, s_scene, uv, 0.0);"));
    assert!(wgsl.contains("let previous_visibility = previous.a;"));
    assert!(wgsl.contains("let occlusion_amount = clamp(params.shadow_fade.y, 0.0, 1.0);"));
    assert!(wgsl.contains("return previous_visibility * mix(transmitted_visibility, 1.0, fade_amount);"));
    assert!(wgsl.contains("let coverage = select(0.0, 1.0, occluder_alpha(sample_position) >= 0.5);"));

    assert!(webgl.contains("float apply_occluder_transmission("));
    assert!(webgl.contains("vec4 previous = texture(u_scene, uv);"));
    assert!(webgl.contains("float previous_visibility = previous.a;"));
    assert!(webgl.contains("float occlusion_amount = clamp(u_occlusion, 0.0, 1.0);"));
    assert!(webgl.contains("previous_visibility * mix(transmitted_visibility, 1.0, fade_amount)"));
    assert!(webgl.contains("float coverage = step(0.5, occluder_alpha(sample_position));"));
}

#[test]
fn every_direct_light_backend_receives_per_light_shadow_strength() {
    for (wgsl_path, webgl_path) in [
        ("wgpu/render/shaders/point_light.wgsl", "web/lighting/point.rs"),
        ("wgpu/render/shaders/spot_light.wgsl", "web/lighting/spot.rs"),
        ("wgpu/render/shaders/directional_light.wgsl", "web/lighting/directional.rs"),
        ("wgpu/render/shaders/area_light.wgsl", "web/lighting/area.rs"),
    ] {
        let wgsl = backend_source(wgsl_path);
        let webgl = backend_source(webgl_path);

        assert!(wgsl.contains("params.shadow.y"), "{wgsl_path}");
        assert!(webgl.contains("u_shadow_strength"), "{webgl_path}");
    }
    for path in [
        "wgpu/render/lighting/point.rs",
        "wgpu/render/lighting/spot.rs",
        "wgpu/render/lighting/directional.rs",
        "wgpu/render/lighting/area.rs",
    ] {
        assert!(
            backend_source(path).contains("params.shadow_strength.clamp(SHADOW_STRENGTH_MIN, SHADOW_STRENGTH_MAX)"),
            "{path}",
        );
    }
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
    assert!(wgsl.contains("let visibility = filtered_visibility("));
    assert_eq!(wgsl.matches("let visibility = filtered_visibility(").count(), 1);

    assert!(webgl.contains("float distance_to_rectangle(vec2 pixel_position)"));
    assert!(webgl.contains("float distance_to_source = distance_to_rectangle(pixel_position);"));
    assert!(webgl.contains("abs(local_position) - half_size"));
    assert!(webgl.contains("length(max(rectangle_offset, vec2(0.0)))"));
    assert!(!webgl.contains("SAMPLE_OFFSETS"));
    assert!(webgl.contains("float visibility = filtered_visibility("));

    let wgsl_visibility = backend_source("wgpu/render/shaders/occlusion.wgsl");
    let webgl_visibility = backend_source("web/lighting/occlusion.rs");
    assert!(wgsl_visibility.contains("area_sample_position(3u)"));
    assert!(webgl_visibility.contains("area_sample_position(3)"));
    assert!(wgsl_visibility.contains("let visibility = (visibility_0 + visibility_1 + visibility_2 + visibility_3) * 0.25;"));
    assert!(webgl_visibility.contains("float visibility = (visibility_0 + visibility_1 + visibility_2 + visibility_3) * 0.25;"));
    assert!(wgsl.contains("accumulated.a"));
    assert!(webgl.contains("accumulated.a"));
}

fn appears_before(source: &str, earlier: &str, later: &str) -> bool {
    let Some(earlier_index) = source.find(earlier) else {
        return false;
    };
    let Some(later_index) = source.find(later) else {
        return false;
    };
    earlier_index < later_index
}

fn backend_source(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("failed to read backend source {}: {error}", path.display());
    })
}
