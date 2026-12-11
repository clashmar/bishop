use bishop::draw::Draw;
use bishop::material::{LightPassGeometry, LightVisibilityParams};
use bishop::types::{Color, Rect};
use bishop::web::{WebContext, WebRenderTarget};

use super::super::initial_visibility;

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
        LightVisibilityParams {
            geometry,
            occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
            pixel_grid_cull_padding: 0.0,
            shadow_fade_strength: 0.0,
            occlusion: 0.5,
            self_shadow_receiver: false,
        },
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
        LightVisibilityParams {
            geometry,
            occluder_bounds: Some(Rect::new(59.0, 4.0, 10.0, 24.0)),
            pixel_grid_cull_padding: 0.0,
            shadow_fade_strength: 0.0,
            occlusion: 0.5,
            self_shadow_receiver: false,
        },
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
        LightVisibilityParams {
            geometry,
            occluder_bounds: Some(Rect::new(43.0, 4.0, 27.0, 24.0)),
            pixel_grid_cull_padding: 0.0,
            shadow_fade_strength: 0.0,
            occlusion: 1.0,
            self_shadow_receiver: true,
        },
    )?;

    let caster_only = context.create_drawable_render_target(120, 32);
    context.apply_light_visibility_mask(
        &coverage,
        &initial,
        &caster_only,
        LightVisibilityParams {
            geometry,
            occluder_bounds: Some(Rect::new(43.0, 4.0, 27.0, 24.0)),
            pixel_grid_cull_padding: 0.0,
            shadow_fade_strength: 0.0,
            occlusion: 1.0,
            self_shadow_receiver: false,
        },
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

pub(super) fn verify(
    context: &mut WebContext,
    coverage: &WebRenderTarget,
) -> Result<(), String> {
    verify_per_occluder_transmission(context, coverage)?;
    verify_visual_occluder_depth_weighted_self_shadow(context)
}
