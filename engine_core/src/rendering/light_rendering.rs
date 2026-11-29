use bishop::prelude::{BishopContext, Camera2D, PointLightPassParams, Vec2};

use crate::ecs::{LightSettings, LightStyle};
use crate::rendering::lighting::{
    CollectedLight, CollectedLightSource, light_pixel_size_in_target,
};
use crate::rendering::render_system_wgpu::RenderSystem;
use crate::rendering::room_layer_draw::CollectedRoomLayerMaps;
use crate::rendering::room_layer_rendering::{
    ContributionLightingPlan, LayerLightingBuffer, LightSourceId, PointLightFailureAction,
    RoutedLight, RoutedLightKind, RoutedOccluder, point_light_failure_action,
};
use crate::worlds::RoomLayer;

pub(super) fn prepare_routed_lights(
    render_cam: &Camera2D,
    target_width: f32,
    target_height: f32,
    world_to_target_scale: f32,
    pixel_grid_origin: Vec2,
    visible_layers: &[RoomLayer],
    layer_maps: &CollectedRoomLayerMaps<'_>,
) -> Vec<RoutedLight> {
    let mut lights = Vec::new();
    let world_to_target_scale = finite_nonnegative(world_to_target_scale, 0.0);
    if world_to_target_scale == 0.0 {
        return lights;
    }

    for &owner_layer in visible_layers {
        for layer_data in layer_maps.for_layer(owner_layer).values() {
            for collected in &layer_data.lighting.lights {
                if !light_has_visible_target(*collected, owner_layer, visible_layers) {
                    continue;
                }

                let mut settings = *collected.settings();
                settings.normalize();
                if settings.intensity <= 0.0 {
                    continue;
                }
                let Some(kind) = route_light_kind(
                    *collected,
                    settings,
                    render_cam,
                    target_width,
                    target_height,
                    world_to_target_scale,
                ) else {
                    continue;
                };
                lights.push(RoutedLight {
                    entity: collected.entity,
                    owner_layer,
                    settings,
                    pixel_size: light_pixel_size_in_target(
                        settings.pixel_size,
                        world_to_target_scale,
                    ),
                    pixel_grid_origin: [pixel_grid_origin.x, pixel_grid_origin.y],
                    shadow: collected.shadow(),
                    kind,
                });
            }
        }
    }

    lights.sort_by_key(|light| (light.entity, light.kind.source_kind()));
    lights
}

fn light_has_visible_target(
    light: CollectedLight<'_>,
    owner_layer: RoomLayer,
    visible_layers: &[RoomLayer],
) -> bool {
    visible_layers.iter().any(|target_layer| {
        crate::rendering::lighting::light_scope_affects_layer(
            light.settings().layer_scope,
            owner_layer,
            *target_layer,
            visible_layers,
        )
    })
}

fn route_light_kind(
    collected: CollectedLight<'_>,
    settings: LightSettings,
    camera: &Camera2D,
    target_width: f32,
    target_height: f32,
    world_to_target_scale: f32,
) -> Option<RoutedLightKind> {
    match collected.source {
        CollectedLightSource::Point { light, center } => {
            let mut validated = *light;
            validated.settings = settings;
            if validated.validate().is_err() {
                return None;
            }
            let screen_center = camera.world_to_screen(center, target_width, target_height);
            let screen_radius_edge = camera.world_to_screen(
                center + Vec2::new(light.radius, 0.0),
                target_width,
                target_height,
            );
            let radius = screen_center.distance(screen_radius_edge);
            (screen_center.is_finite() && radius.is_finite()).then_some(RoutedLightKind::Point {
                center: screen_center,
                radius,
                attenuation: light.attenuation,
            })
        }
        CollectedLightSource::Spot {
            light,
            origin,
            direction,
        } => {
            let mut validated = *light;
            validated.settings = settings;
            if validated.validate().is_err() {
                return None;
            }
            let screen_origin = camera.world_to_screen(origin, target_width, target_height);
            let screen_direction = world_direction_to_screen(
                camera,
                direction,
                target_width,
                target_height,
            )?;
            let range = world_to_target_scale * light.range;
            (screen_origin.is_finite() && range.is_finite()).then_some(RoutedLightKind::Spot {
                origin: screen_origin,
                direction: screen_direction,
                range,
                attenuation: light.attenuation,
                inner_angle_radians: light.inner_angle_degrees.to_radians(),
                outer_angle_radians: light.outer_angle_degrees.to_radians(),
            })
        }
        CollectedLightSource::Directional { light, direction } => {
            let mut validated = *light;
            validated.settings = settings;
            if validated.validate().is_err() {
                return None;
            }
            Some(RoutedLightKind::Directional {
                direction: world_direction_to_screen(
                    camera,
                    direction,
                    target_width,
                    target_height,
                )?,
            })
        }
        CollectedLightSource::Area { light, center } => {
            let mut validated = *light;
            validated.settings = settings;
            if validated.validate().is_err() {
                return None;
            }
            let screen_center = camera.world_to_screen(center, target_width, target_height);
            let width = light.width * world_to_target_scale;
            let height = light.height * world_to_target_scale;
            let authored_rotation = light.rotation_degrees.to_radians();
            let area_axis = Vec2::new(authored_rotation.cos(), authored_rotation.sin());
            let screen_area_axis =
                world_direction_to_screen(camera, area_axis, target_width, target_height)?;
            let rotation_radians = screen_area_axis.y.atan2(screen_area_axis.x);
            let range = light.range * world_to_target_scale;
            (screen_center.is_finite()
                && width.is_finite()
                && height.is_finite()
                && rotation_radians.is_finite()
                && range.is_finite())
            .then_some(RoutedLightKind::Area {
                center: screen_center,
                width,
                height,
                rotation_radians,
                range,
                attenuation: light.attenuation,
            })
        }
    }
}

fn world_direction_to_screen(
    camera: &Camera2D,
    direction: Vec2,
    target_width: f32,
    target_height: f32,
) -> Option<Vec2> {
    let origin = camera.world_to_screen(Vec2::ZERO, target_width, target_height);
    let endpoint = camera.world_to_screen(direction, target_width, target_height);
    let screen_direction = endpoint - origin;
    let length_squared = screen_direction.length_squared();
    (screen_direction.is_finite() && length_squared.is_finite() && length_squared > 0.0)
        .then_some(screen_direction / length_squared.sqrt())
}

fn finite_nonnegative(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        fallback
    }
}

pub(super) fn apply_routed_lights<C, F>(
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

    for light in &plan.lights {
        let RoutedLightKind::Point {
            center,
            radius,
            attenuation,
        } = light.kind
        else {
            continue;
        };
        if radius <= 0.0 || light.settings.intensity <= 0.0 {
            continue;
        }

        let visibility_mask = if let Some(occlusion_set) = plan
            .occlusion_set_for_light(LightSourceId {
                entity: light.entity,
                kind: light.kind.source_kind(),
            })
            .filter(|set| !set.occluders.is_empty())
        {
            let params = point_pass_params(*light, center, radius, attenuation);
            match render_system.draw_visibility_mask(ctx, contribution, params, |ctx| {
                draw_occluders(ctx, &occlusion_set.occluders, params)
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
        let params = point_pass_params(*light, center, radius, attenuation);
        let (pass_result, used_visibility_mask) = {
            let used_visibility_mask = visibility_mask.is_some();
            let result = render_system.apply_point_light(
                ctx,
                contribution,
                illumination_source,
                visibility_mask,
                params,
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

fn point_pass_params(
    light: RoutedLight,
    center: Vec2,
    radius: f32,
    attenuation: f32,
) -> PointLightPassParams {
    PointLightPassParams {
        center: [center.x, center.y],
        color: [
            light.settings.color.x,
            light.settings.color.y,
            light.settings.color.z,
        ],
        intensity: light.settings.intensity,
        radius,
        attenuation,
        pixelated: light.settings.style == LightStyle::Pixel,
        pixel_size: light.pixel_size,
        pixel_grid_origin: light.pixel_grid_origin,
    }
}
