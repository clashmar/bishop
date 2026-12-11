use bishop::camera::Camera;
use bishop::draw::Draw;
use bishop::material::{LightPassGeometry, LightPassParams, LightVisibilityParams, RenderOps};
use bishop::types::{Color, Rect};
use bishop::web::{WebContext, WebRenderTarget};

use super::pixel_luminance;

pub(super) fn render(
    context: &mut WebContext,
    albedo: &WebRenderTarget,
    illumination: &WebRenderTarget,
    proof: &WebRenderTarget,
) -> Result<(), String> {
    let area_geometry = LightPassGeometry::Area {
        center: [72.0, 16.0],
        width: 32.0,
        height: 16.0,
        rotation_radians: 0.0,
        range: 20.0,
        attenuation: 6.0,
    };
    let area_params = LightPassParams {
        geometry: area_geometry,
        color: [1.0, 1.0, 1.0],
        intensity: 1.0,
        pixelated: false,
        pixel_size: 1.0,
        pixel_grid_origin: [0.0, 0.0],
        shadow_softness: 0.0,
        shadow_strength: 1.0,
    };
    let area_illumination = context.create_drawable_render_target(120, 32);
    let area_output = context.create_drawable_render_target(120, 32);
    context.apply_light_pass(&illumination, &area_illumination, None, area_params)?;
    context.composite_lighting_pass(albedo, &area_illumination, &area_output)?;

    let area_rotated_params = LightPassParams {
        geometry: LightPassGeometry::Area {
            center: [72.0, 16.0],
            width: 32.0,
            height: 16.0,
            rotation_radians: std::f32::consts::FRAC_PI_2,
            range: 20.0,
            attenuation: 6.0,
        },
        ..area_params
    };
    let area_rotated_illumination = context.create_drawable_render_target(120, 32);
    let area_rotated_output = context.create_drawable_render_target(120, 32);
    context.apply_light_pass(
        &illumination,
        &area_rotated_illumination,
        None,
        area_rotated_params,
    )?;
    context.composite_lighting_pass(
        albedo,
        &area_rotated_illumination,
        &area_rotated_output,
    )?;

    let area_shadow_geometry = LightPassGeometry::Area {
        center: [72.0, 16.0],
        width: 32.0,
        height: 16.0,
        rotation_radians: 0.0,
        range: 64.0,
        attenuation: 1.0,
    };
    let area_shadow_params = LightPassParams {
        geometry: area_shadow_geometry,
        ..area_params
    };
    let area_coverage = context.create_drawable_render_target(120, 32);
    let area_visibility = context.create_drawable_render_target(120, 32);
    let area_shadow_unoccluded_illumination = context.create_drawable_render_target(120, 32);
    let area_shadow_unoccluded_output = context.create_drawable_render_target(120, 32);
    let area_shadowed_illumination = context.create_drawable_render_target(120, 32);
    let area_shadowed_output = context.create_drawable_render_target(120, 32);
    let area_unlit_output = context.create_drawable_render_target(120, 32);
    context.composite_lighting_pass(albedo, illumination, &area_unlit_output)?;
    context.apply_light_pass(
        &illumination,
        &area_shadow_unoccluded_illumination,
        None,
        area_shadow_params,
    )?;
    context.composite_lighting_pass(
        albedo,
        &area_shadow_unoccluded_illumination,
        &area_shadow_unoccluded_output,
    )?;
    context.begin_render_to_target(&area_coverage);
    context.clear_background(Color::TRANSPARENT);
    context.draw_rectangle(44.0, 13.0, 8.0, 3.0, Color::WHITE);
    context.end_render_to_target();
    let initial_visibility = super::initial_visibility(context, 120, 32);
    context.apply_light_visibility_mask(
        &area_coverage,
        &initial_visibility,
        &area_visibility,
        LightVisibilityParams {
            geometry: area_shadow_geometry,
            occluder_bounds: Some(Rect::new(43.0, 12.0, 10.0, 5.0)),
            pixel_grid_cull_padding: 0.0,
            shadow_fade_strength: 0.0,
            occlusion: 1.0,
            self_shadow_receiver: false,
        },
    )?;
    context.apply_light_pass(
        &illumination,
        &area_shadowed_illumination,
        Some(&area_visibility),
        area_shadow_params,
    )?;
    context.composite_lighting_pass(
        albedo,
        &area_shadowed_illumination,
        &area_shadowed_output,
    )?;

    let area_center = context.read_render_target_pixel(&area_output, 72, 16)?;
    let area_quadrants = [
        context.read_render_target_pixel(&area_output, 64, 12)?,
        context.read_render_target_pixel(&area_output, 80, 12)?,
        context.read_render_target_pixel(&area_output, 64, 20)?,
        context.read_render_target_pixel(&area_output, 80, 20)?,
    ];
    let area_horizontal_edge = context.read_render_target_pixel(&area_output, 86, 16)?;
    let area_near_falloff = context.read_render_target_pixel(&area_output, 54, 16)?;
    let area_outside = context.read_render_target_pixel(&area_output, 40, 16)?;
    let area_rotated_horizontal_edge =
        context.read_render_target_pixel(&area_rotated_output, 86, 16)?;
    let area_shadow_baseline = context.read_render_target_pixel(&area_unlit_output, 30, 16)?;
    let area_shadow_unoccluded =
        context.read_render_target_pixel(&area_shadow_unoccluded_output, 30, 16)?;
    let area_shadow_partial = context.read_render_target_pixel(&area_shadowed_output, 30, 16)?;
    if area_quadrants
        .into_iter()
        .any(|pixel| pixel_luminance(area_center).abs_diff(pixel_luminance(pixel)) > 3)
        || pixel_luminance(area_center).saturating_sub(pixel_luminance(area_near_falloff)) < 3
        || pixel_luminance(area_near_falloff) <= pixel_luminance(area_outside)
        || pixel_luminance(area_horizontal_edge)
            .saturating_sub(pixel_luminance(area_rotated_horizontal_edge))
            < 3
        || pixel_luminance(area_shadow_partial) <= pixel_luminance(area_shadow_baseline)
        || pixel_luminance(area_shadow_partial) >= pixel_luminance(area_shadow_unoccluded)
    {
        return Err(format!(
            "area-light proof failed: center={area_center:?}, quadrants={area_quadrants:?}, edge={area_horizontal_edge:?}, near_falloff={area_near_falloff:?}, outside={area_outside:?}, rotated_edge={area_rotated_horizontal_edge:?}, shadow baseline={area_shadow_baseline:?}, unoccluded={area_shadow_unoccluded:?}, partial={area_shadow_partial:?}",
        ));
    }
    context.begin_render_to_target(proof);
    context.set_default_camera();
    context.draw_render_target(&area_output, 0.0, 32.0, 60.0, 16.0);
    context.draw_render_target(&area_rotated_output, 60.0, 32.0, 60.0, 16.0);
    context.end_render_to_target();
    println!("BISHOP_WEBGL_AREA_LIGHT_OK cases=continuous-footprint,rotation,partial-visibility");
    Ok(())
}
