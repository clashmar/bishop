use bishop::draw::Draw;
use bishop::material::{LightPassGeometry, LightPassParams, LightVisibilityParams, RenderOps};
use bishop::types::{Color, Rect};
use bishop::web::{WebContext, WebRenderTarget};

mod fade;
mod occluders;
mod support;

use super::initial_visibility;
use support::light_geometry_cases;

use super::pixel_luminance;

pub(super) fn verify(
    context: &mut WebContext,
    albedo: &WebRenderTarget,
    coverage: &WebRenderTarget,
    illumination: &WebRenderTarget,
) -> Result<(), String> {
    let cases = light_geometry_cases();
    let previous_visibility = initial_visibility(context, 120, 32);

    occluders::verify(context, coverage)?;

    for (kind, geometry) in cases {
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
            LightVisibilityParams {
                geometry,
                occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
                pixel_grid_cull_padding: 0.0,
                shadow_fade_strength: 0.0,
                occlusion: 1.0,
                self_shadow_receiver: false,
            },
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
    fade::verify(context, coverage)?;
    println!("BISHOP_WEBGL_SOFT_SHADOWS_OK kinds=point,spot,directional,area cases=hard,soft,strength-0,0.5,1,fade-strength=0,0.5,1,wide-radii=2,4,8,48,opaque-core crisp-geometry-edge=true smooth-penumbra=true");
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
