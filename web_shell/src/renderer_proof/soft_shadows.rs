use bishop::draw::Draw;
use bishop::material::{LightPassGeometry, LightPassParams, RenderOps};
use bishop::types::{Color, Rect};
use bishop::web::{WebContext, WebRenderTarget};

use super::pixel_luminance;

fn verify_per_occluder_transmission(
    context: &mut WebContext,
    first_coverage: &WebRenderTarget,
) -> Result<(), String> {
    let geometry = LightPassGeometry::Point {
        center: [16.0, 16.0],
        radius: 100.0,
        attenuation: 1.0,
    };
    let initial = initial_visibility(context, 120, 32);
    let first_half = context.create_drawable_render_target(120, 32);
    context.apply_light_visibility_mask(
        first_coverage,
        &initial,
        &first_half,
        geometry,
        Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
        0.0,
        0.0,
        0.5,
        false,
    )?;

    let second_coverage = context.create_drawable_render_target(120, 32);
    context.begin_render_to_target(&second_coverage);
    context.clear_background(Color::TRANSPARENT);
    context.draw_rectangle(60.0, 5.0, 8.0, 22.0, Color::WHITE);
    context.end_render_to_target();
    let two_half = context.create_drawable_render_target(120, 32);
    context.apply_light_visibility_mask(
        &second_coverage,
        &first_half,
        &two_half,
        geometry,
        Some(Rect::new(59.0, 4.0, 10.0, 24.0)),
        0.0,
        0.0,
        0.5,
        false,
    )?;

    let first_visibility = context.read_render_target_pixel(&first_half, 88, 16)?[3];
    let two_visibility = context.read_render_target_pixel(&two_half, 88, 16)?[3];
    if (i16::from(first_visibility) - 128).abs() > 8
        || (i16::from(two_visibility) - 64).abs() > 8
    {
        return Err(format!(
            "per-occluder transmission did not multiply independently: one half={first_visibility}, two halves={two_visibility}"
        ));
    }
    Ok(())
}

fn verify_visual_occluder_depth_weighted_self_shadow(context: &mut WebContext) -> Result<(), String> {
    let coverage = context.create_drawable_render_target(120, 32);
    context.begin_render_to_target(&coverage);
    context.clear_background(Color::TRANSPARENT);
    context.draw_rectangle(43.0, 4.0, 27.0, 24.0, Color::WHITE);
    context.end_render_to_target();

    let geometry = LightPassGeometry::Point {
        center: [16.0, 16.0],
        radius: 100.0,
        attenuation: 1.0,
    };
    let initial = initial_visibility(context, 120, 32);
    let self_shadowed = context.create_drawable_render_target(120, 32);
    context.apply_light_visibility_mask(
        &coverage,
        &initial,
        &self_shadowed,
        geometry,
        Some(Rect::new(43.0, 4.0, 27.0, 24.0)),
        0.0,
        0.0,
        1.0,
        true,
    )?;

    let caster_only = context.create_drawable_render_target(120, 32);
    context.apply_light_visibility_mask(
        &coverage,
        &initial,
        &caster_only,
        geometry,
        Some(Rect::new(43.0, 4.0, 27.0, 24.0)),
        0.0,
        0.0,
        1.0,
        false,
    )?;

    let near_edge = context.read_render_target_pixel(&self_shadowed, 44, 16)?;
    let interior = context.read_render_target_pixel(&self_shadowed, 56, 16)?;
    let deep_interior = context.read_render_target_pixel(&self_shadowed, 68, 16)?;
    let caster_pixel = context.read_render_target_pixel(&caster_only, 68, 16)?;
    let external_shadow = context.read_render_target_pixel(&self_shadowed, 90, 16)?;
    let unshadowed_side = context.read_render_target_pixel(&self_shadowed, 30, 16)?;
    if near_edge[3] < 220
        || !(96..=180).contains(&interior[3])
        || deep_interior[3] > 64
        || interior[3] <= deep_interior[3].saturating_add(64)
        || caster_pixel[3] < 240
        || external_shadow[3] > 16
        || unshadowed_side[3] < 240
        || deep_interior[0] < 240
    {
        return Err(format!(
            "depth-weighted visual occluder self-shadow proof failed: near-edge={near_edge:?}, interior={interior:?}, deep-interior={deep_interior:?}, caster-only={caster_pixel:?}, external={external_shadow:?}, unshadowed-side={unshadowed_side:?}"
        ));
    }
    Ok(())
}

fn initial_visibility(context: &mut WebContext, width: u32, height: u32) -> WebRenderTarget {
    let target = context.create_drawable_render_target(width, height);
    context.begin_render_to_target(&target);
    context.clear_background(Color::new(0.0, 0.0, 0.0, 1.0));
    context.end_render_to_target();
    target
}

pub(super) fn verify(
    context: &mut WebContext,
    albedo: &WebRenderTarget,
    coverage: &WebRenderTarget,
    illumination: &WebRenderTarget,
) -> Result<(), String> {
    let cases = [
        (
            "point",
            LightPassGeometry::Point {
                center: [16.0, 16.0],
                radius: 100.0,
                attenuation: 1.0,
            },
        ),
        (
            "spot",
            LightPassGeometry::Spot {
                origin: [16.0, 16.0],
                direction: [1.0, 0.0],
                range: 100.0,
                attenuation: 1.0,
                inner_angle_radians: 0.2,
                outer_angle_radians: 1.2,
            },
        ),
        (
            "directional",
            LightPassGeometry::Directional {
                direction: [1.0, 0.0],
            },
        ),
        (
            "area",
            LightPassGeometry::Area {
                center: [16.0, 16.0],
                width: 16.0,
                height: 12.0,
                rotation_radians: 0.0,
                range: 100.0,
                attenuation: 1.0,
            },
        ),
    ];

    verify_per_occluder_transmission(context, coverage)?;
    verify_visual_occluder_depth_weighted_self_shadow(context)?;

    for (kind, geometry) in cases {
        let previous_visibility = initial_visibility(context, 120, 32);
        let visibility = context.create_drawable_render_target(120, 32);
        let unshadowed_illumination = context.create_drawable_render_target(120, 32);
        let unshadowed_output = context.create_drawable_render_target(120, 32);
        let hard_illumination = context.create_drawable_render_target(120, 32);
        let hard_output = context.create_drawable_render_target(120, 32);
        let soft_illumination = context.create_drawable_render_target(120, 32);
        let soft_output = context.create_drawable_render_target(120, 32);
        let strength_zero_illumination = context.create_drawable_render_target(120, 32);
        let strength_zero_output = context.create_drawable_render_target(120, 32);
        let strength_half_illumination = context.create_drawable_render_target(120, 32);
        let strength_half_output = context.create_drawable_render_target(120, 32);
        context.apply_light_visibility_mask(
            coverage,
            &previous_visibility,
            &visibility,
            geometry,
            Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
            0.0,
            0.0,
            1.0,
            false,
        )?;

        let params = LightPassParams {
            geometry,
            color: [1.0, 1.0, 1.0],
            intensity: 2.0,
            pixelated: false,
            pixel_size: 1.0,
            pixel_grid_origin: [0.0, 0.0],
            shadow_softness: 0.0,
            shadow_strength: 1.0,
        };
        context.apply_light_pass(illumination, &unshadowed_illumination, None, params)?;
        context.composite_lighting_pass(albedo, &unshadowed_illumination, &unshadowed_output)?;
        context.apply_light_pass(
            illumination,
            &hard_illumination,
            Some(&visibility),
            params,
        )?;
        context.composite_lighting_pass(albedo, &hard_illumination, &hard_output)?;
        context.apply_light_pass(
            illumination,
            &soft_illumination,
            Some(&visibility),
            LightPassParams {
                shadow_softness: 8.0,
                ..params
            },
        )?;
        context.composite_lighting_pass(albedo, &soft_illumination, &soft_output)?;
        context.apply_light_pass(
            illumination,
            &strength_zero_illumination,
            Some(&visibility),
            LightPassParams {
                shadow_strength: 0.0,
                ..params
            },
        )?;
        context.composite_lighting_pass(
            albedo,
            &strength_zero_illumination,
            &strength_zero_output,
        )?;
        context.apply_light_pass(
            illumination,
            &strength_half_illumination,
            Some(&visibility),
            LightPassParams {
                shadow_strength: 0.5,
                ..params
            },
        )?;
        context.composite_lighting_pass(
            albedo,
            &strength_half_illumination,
            &strength_half_output,
        )?;

        let unshadowed_edge = context.read_render_target_pixel(&unshadowed_output, 54, 2)?;
        let hard_edge = context.read_render_target_pixel(&hard_output, 54, 2)?;
        let soft_edge = context.read_render_target_pixel(&soft_output, 54, 2)?;
        let unshadowed_core = context.read_render_target_pixel(&unshadowed_output, 60, 16)?;
        let hard_core = context.read_render_target_pixel(&hard_output, 60, 16)?;
        let soft_core = context.read_render_target_pixel(&soft_output, 60, 16)?;
        let strength_zero_core = context.read_render_target_pixel(&strength_zero_output, 60, 16)?;
        let strength_half_core = context.read_render_target_pixel(&strength_half_output, 60, 16)?;
        let albedo_occluder = context.read_render_target_pixel(albedo, 48, 16)?;
        let hard_occluder_edge = context.read_render_target_pixel(&hard_output, 44, 16)?;
        let soft_occluder_edge = context.read_render_target_pixel(&soft_output, 44, 16)?;
        let soft_occluder = context.read_render_target_pixel(&soft_output, 48, 16)?;
        let hard_lit_side = context.read_render_target_pixel(&hard_output, 40, 16)?;
        let soft_lit_side = context.read_render_target_pixel(&soft_output, 40, 16)?;

        if pixel_luminance(soft_edge) <= pixel_luminance(hard_edge)
            || pixel_luminance(soft_edge) >= pixel_luminance(unshadowed_edge)
            || pixel_luminance(hard_core) >= pixel_luminance(unshadowed_core)
            || pixel_luminance(soft_core) >= pixel_luminance(unshadowed_core)
            || pixel_luminance(soft_core) != pixel_luminance(hard_core)
            || pixel_luminance(strength_zero_core) != pixel_luminance(unshadowed_core)
            || pixel_luminance(strength_half_core) <= pixel_luminance(hard_core)
            || pixel_luminance(strength_half_core) >= pixel_luminance(unshadowed_core)
            || pixel_luminance(soft_occluder_edge) != pixel_luminance(hard_occluder_edge)
            || pixel_luminance(soft_lit_side) != pixel_luminance(hard_lit_side)
            || soft_occluder[3] != albedo_occluder[3]
        {
            return Err(format!(
                "{kind} soft-shadow proof failed: unshadowed edge={unshadowed_edge:?}, hard edge={hard_edge:?}, soft edge={soft_edge:?}, unshadowed core={unshadowed_core:?}, hard core={hard_core:?}, soft core={soft_core:?}, strength zero core={strength_zero_core:?}, strength half core={strength_half_core:?}, albedo occluder={albedo_occluder:?}, hard occluder edge={hard_occluder_edge:?}, soft occluder edge={soft_occluder_edge:?}, soft occluder={soft_occluder:?}, hard lit side={hard_lit_side:?}, soft lit side={soft_lit_side:?}",
            ));
        }
    }

    verify_spot_penumbra_is_smooth(context, illumination)?;
    verify_shadow_fade_strength(context, coverage)?;
    println!("BISHOP_WEBGL_SOFT_SHADOWS_OK kinds=point,spot,directional,area cases=hard,soft,strength-0,0.5,1,fade-strength=0,0.5,1,wide-radii=2,4,8,48,opaque-core crisp-geometry-edge=true smooth-penumbra=true");
    Ok(())
}


fn verify_shadow_fade_strength(
    context: &mut WebContext,
    coverage: &WebRenderTarget,
) -> Result<(), String> {
    let cases = [
        (
            "point",
            LightPassGeometry::Point {
                center: [16.0, 16.0],
                radius: 100.0,
                attenuation: 1.0,
            },
        ),
        (
            "spot",
            LightPassGeometry::Spot {
                origin: [16.0, 16.0],
                direction: [1.0, 0.0],
                range: 100.0,
                attenuation: 1.0,
                inner_angle_radians: 0.2,
                outer_angle_radians: 1.2,
            },
        ),
        (
            "directional",
            LightPassGeometry::Directional {
                direction: [1.0, 0.0],
            },
        ),
        (
            "area",
            LightPassGeometry::Area {
                center: [16.0, 16.0],
                width: 16.0,
                height: 12.0,
                rotation_radians: 0.0,
                range: 100.0,
                attenuation: 1.0,
            },
        ),
    ];

    for (kind, geometry) in cases {
        let fade_source = context.create_drawable_render_target(120, 32);
        context.begin_render_to_target(&fade_source);
        context.clear_background(Color::TRANSPARENT);
        context.end_render_to_target();
        let previous_visibility = initial_visibility(context, 120, 32);
        let no_fade_visibility = context.create_drawable_render_target(120, 32);
        let half_fade_visibility = context.create_drawable_render_target(120, 32);
        let full_fade_visibility = context.create_drawable_render_target(120, 32);
        let unshadowed = context.create_drawable_render_target(120, 32);
        let hard_shadow = context.create_drawable_render_target(120, 32);
        let half_faded_shadow = context.create_drawable_render_target(120, 32);
        let fully_faded_shadow = context.create_drawable_render_target(120, 32);
        context.apply_light_visibility_mask(
            coverage,
            &previous_visibility,
            &no_fade_visibility,
            geometry,
            Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
            0.0,
            0.0,
            1.0,
            false,
        )?;
        context.apply_light_visibility_mask(
            coverage,
            &previous_visibility,
            &half_fade_visibility,
            geometry,
            Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
            0.0,
            0.5,
            1.0,
            false,
        )?;
        context.apply_light_visibility_mask(
            coverage,
            &previous_visibility,
            &full_fade_visibility,
            geometry,
            Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
            0.0,
            1.0,
            1.0,
            false,
        )?;

        let params = LightPassParams {
            geometry,
            color: [1.0, 1.0, 1.0],
            intensity: 2.0,
            pixelated: false,
            pixel_size: 1.0,
            pixel_grid_origin: [0.0, 0.0],
            shadow_softness: 0.0,
            shadow_strength: 1.0,
        };
        context.apply_light_pass(&fade_source, &unshadowed, None, params)?;
        context.apply_light_pass(
            &fade_source,
            &hard_shadow,
            Some(&no_fade_visibility),
            params,
        )?;
        context.apply_light_pass(
            &fade_source,
            &half_faded_shadow,
            Some(&half_fade_visibility),
            params,
        )?;
        context.apply_light_pass(
            &fade_source,
            &fully_faded_shadow,
            Some(&full_fade_visibility),
            params,
        )?;
        let unshadowed_core = context.read_render_target_pixel(&unshadowed, 80, 16)?;
        let hard_core = context.read_render_target_pixel(&hard_shadow, 80, 16)?;
        let half_faded_core = context.read_render_target_pixel(&half_faded_shadow, 80, 16)?;
        let fully_faded_core = context.read_render_target_pixel(&fully_faded_shadow, 80, 16)?;
        let unshadowed_luminance = pixel_luminance(unshadowed_core);
        let hard_luminance = pixel_luminance(hard_core);
        let half_luminance = pixel_luminance(half_faded_core);
        let full_luminance = pixel_luminance(fully_faded_core);
        let half_fade_delta = half_luminance.saturating_sub(hard_luminance);
        let full_fade_delta = full_luminance.saturating_sub(hard_luminance);
        if half_luminance <= hard_luminance
            || full_luminance <= half_luminance
            || full_luminance >= unshadowed_luminance
            || half_fade_delta as f32 <= unshadowed_luminance as f32 * 0.05
            || full_fade_delta as f32 <= unshadowed_luminance as f32 * 0.15
        {
            return Err(format!(
                "{kind} linear fade failed: unshadowed={unshadowed_core:?}, hard={hard_core:?}, half={half_faded_core:?}, full={fully_faded_core:?}",
            ));
        }
    }
    Ok(())
}

fn verify_spot_penumbra_is_smooth(
    context: &mut WebContext,
    illumination: &WebRenderTarget,
) -> Result<(), String> {
    let visibility = context.create_drawable_render_target(120, 32);
    let hard_illumination = context.create_drawable_render_target(120, 32);
    context.begin_render_to_target(&visibility);
    context.clear_background(Color::TRANSPARENT);
    context.draw_rectangle(60.0, 0.0, 60.0, 32.0, Color::new(0.0, 1.0, 1.0, 1.0));
    context.end_render_to_target();

    let params = LightPassParams {
        geometry: LightPassGeometry::Spot {
            origin: [16.0, 16.0],
            direction: [1.0, 0.0],
            range: 100.0,
            attenuation: 0.0,
            inner_angle_radians: 0.4,
            outer_angle_radians: 0.8,
        },
        color: [1.0, 1.0, 1.0],
        intensity: 2.0,
        pixelated: false,
        pixel_size: 1.0,
        pixel_grid_origin: [0.0, 0.0],
        shadow_softness: 0.0,
        shadow_strength: 1.0,
    };
    context.apply_light_pass(illumination, &hard_illumination, Some(&visibility), params)?;
    let hard_left = context.read_render_target_pixel(&hard_illumination, 59, 16)?;
    let hard_right = context.read_render_target_pixel(&hard_illumination, 60, 16)?;
    if pixel_luminance(hard_right).saturating_sub(pixel_luminance(hard_left)) < 100 {
        return Err(format!(
            "spot hard-shadow fixture has no distinct edge: ({hard_left:?}, {hard_right:?})",
        ));
    }
    for radius in [2.0, 4.0, 8.0, 48.0] {
        let soft_illumination = context.create_drawable_render_target(120, 32);
        context.apply_light_pass(
            illumination,
            &soft_illumination,
            Some(&visibility),
            LightPassParams {
                shadow_softness: radius,
                ..params
            },
        )?;
        let soft_profile = (48..=72)
            .map(|x| context.read_render_target_pixel(&soft_illumination, x, 16))
            .collect::<Result<Vec<_>, _>>()?;
        let maximum_step = soft_profile
            .windows(2)
            .map(|pair| pixel_luminance(pair[0]).abs_diff(pixel_luminance(pair[1])))
            .max()
            .unwrap_or(0);
        let monotonic = soft_profile
            .windows(2)
            .all(|pair| pixel_luminance(pair[0]) <= pixel_luminance(pair[1]));
        if !monotonic || (radius == 48.0 && maximum_step > 50) {
            return Err(format!(
                "spot softness {radius} has visible contour steps: maximum soft-edge luminance step={maximum_step}",
            ));
        }
    }
    Ok(())
}
