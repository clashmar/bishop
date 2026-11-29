use bishop::prelude::{BishopContext, PointLightPassParams};

use crate::rendering::render_system_wgpu::RenderSystem;
use crate::rendering::room_layer_rendering::{
    ContributionLightingPlan, LayerLightingBuffer, PointLightFailureAction, RoutedOccluder,
    point_light_failure_action,
};

pub(crate) fn apply_point_lights<C, F>(
    ctx: &mut C,
    render_system: &mut RenderSystem,
    plan: &ContributionLightingPlan,
    mut illumination_source: LayerLightingBuffer,
    mut draw_occluders: F,
) -> (LayerLightingBuffer, bool)
where
    C: BishopContext,
    F: FnMut(&mut C, &[RoutedOccluder], PointLightPassParams) -> Result<(), String>,
{
    let contribution = plan.contribution;
    let mut lighting_succeeded = true;

    for light in &plan.point_lights {
        if light.params.radius <= 0.0 || light.params.intensity <= 0.0 {
            continue;
        }

        let occlusion_set = plan
            .occlusion_set_for_light(light.entity)
            .filter(|set| !set.occluders.is_empty());
        let visibility_mask = if let Some(occlusion_set) = occlusion_set {
            match render_system.draw_visibility_mask(ctx, contribution, light.params, |ctx| {
                draw_occluders(ctx, &occlusion_set.occluders, light.params)
            }) {
                Ok(mask) => Some(mask),
                Err(error) => {
                    render_system.report_visibility_mask_failure(
                        contribution,
                        light.entity,
                        &error,
                    );
                    continue;
                }
            }
        } else {
            None
        };
        let (pass_result, used_visibility_mask) = {
            let used_visibility_mask = visibility_mask.is_some();
            let result = render_system.apply_point_light(
                ctx,
                contribution,
                illumination_source,
                visibility_mask,
                light.params,
            );
            (result, used_visibility_mask)
        };
        match pass_result {
            Ok(next_source) => illumination_source = next_source,
            Err(error) => match point_light_failure_action(used_visibility_mask) {
                PointLightFailureAction::SkipLight => {
                    render_system.report_visibility_mask_failure(
                        contribution,
                        light.entity,
                        &error,
                    );
                }
                PointLightFailureAction::AbortLighting => {
                    RenderSystem::report_pass_failure(&error);
                    lighting_succeeded = false;
                    break;
                }
            },
        }
    }

    (illumination_source, lighting_succeeded)
}
