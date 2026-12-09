use bishop::draw::Draw;
use bishop::material::{LightPassGeometry, LightPassParams, LightVisibilityParams, RenderOps};
use bishop::types::{Color, Rect};
use bishop::web::{WebContext, WebRenderTarget};

use super::pixel_luminance;
use super::super::initial_visibility;
use super::support::light_geometry_cases;

pub(super) fn verify(
    context: &mut WebContext,
    coverage: &WebRenderTarget,
) -> Result<(), String> {
    let cases = light_geometry_cases();
    let previous_visibility = initial_visibility(context, 120, 32);

    for (kind, geometry) in cases {
        let fade_source = context.create_drawable_render_target(120, 32);
        context.begin_render_to_target(&fade_source);
        context.clear_background(Color::TRANSPARENT);
        context.end_render_to_target();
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
            LightVisibilityParams {
                geometry,
                occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
                pixel_grid_cull_padding: 0.0,
                shadow_fade_strength: 0.0,
                occlusion: 1.0,
                self_shadow_receiver: false,
            },
        )?;
        context.apply_light_visibility_mask(
            coverage,
            &previous_visibility,
            &half_fade_visibility,
            LightVisibilityParams {
                geometry,
                occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
                pixel_grid_cull_padding: 0.0,
                shadow_fade_strength: 0.5,
                occlusion: 1.0,
                self_shadow_receiver: false,
            },
        )?;
        context.apply_light_visibility_mask(
            coverage,
            &previous_visibility,
            &full_fade_visibility,
            LightVisibilityParams {
                geometry,
                occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
                pixel_grid_cull_padding: 0.0,
                shadow_fade_strength: 1.0,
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
