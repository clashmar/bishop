use std::f32::consts::FRAC_1_SQRT_2;

use bishop::prelude::{BishopContext, Camera2D, LightPassGeometry, LightPassParams, Vec2};
use bishop::types::Rect;

use crate::ecs::{LightSettings, LightStyle};
use crate::rendering::lighting::{
    CollectedLight, CollectedLightSource, light_pixel_size_in_target,
};
use crate::rendering::render_system_wgpu::RenderSystem;
use crate::rendering::room_layer_draw::CollectedRoomLayerMaps;
use crate::rendering::room_layer_rendering::{
    ContributionLightingPlan, LayerLightingBuffer, LightSourceId, LightFailureAction,
    RoutedLight, RoutedLightKind, RoutedOccluder, light_failure_action,
};
use crate::worlds::{Room, RoomLayer};

pub(super) fn prepare_routed_lights(
    render_cam: &Camera2D,
    target_width: f32,
    target_height: f32,
    world_to_target_scale: f32,
    pixel_grid_origin: Vec2,
    room: &Room,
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
                let shadow = collected.shadow();
                lights.push(RoutedLight {
                    entity: collected.entity,
                    owner_layer,
                    settings,
                    pixel_size: light_pixel_size_in_target(
                        settings.pixel_size,
                        world_to_target_scale,
                    ),
                    pixel_grid_origin: [pixel_grid_origin.x, pixel_grid_origin.y],
                    shadow,
                    shadow_softness_pixels: world_distance_in_target(
                        shadow.softness,
                        world_to_target_scale,
                    ),
                    shadow_fade_strength: shadow.fade_strength,
                    kind,
                });
            }
        }
    }

    if let Some(room_light) = route_room_directional_light(
        room,
        render_cam,
        target_width,
        target_height,
        world_to_target_scale,
        pixel_grid_origin,
        visible_layers,
    ) {
        lights.push(room_light);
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

fn route_room_directional_light(
    room: &Room,
    camera: &Camera2D,
    target_width: f32,
    target_height: f32,
    world_to_target_scale: f32,
    pixel_grid_origin: Vec2,
    visible_layers: &[RoomLayer],
) -> Option<RoutedLight> {
    let light = room.directional_light;
    if !light.enabled {
        return None;
    }
    let owner_layer = visible_layers.first().copied()?;
    let mut settings = light.all_visible_settings();
    settings.normalize();
    let validated = crate::worlds::RoomDirectionalLight { settings, ..light };
    if validated.validate().is_err() {
        return None;
    }
    let direction = world_direction_to_screen(
        camera,
        light.normalized_direction()?,
        target_width,
        target_height,
    )?;
    Some(RoutedLight {
        entity: room.singleton,
        owner_layer,
        settings,
        pixel_size: light_pixel_size_in_target(settings.pixel_size, world_to_target_scale),
        pixel_grid_origin: [pixel_grid_origin.x, pixel_grid_origin.y],
        shadow: light.shadow,
        shadow_softness_pixels: world_distance_in_target(
            light.shadow.softness,
            world_to_target_scale,
        ),
        shadow_fade_strength: light.shadow.fade_strength,
        kind: RoutedLightKind::Directional { direction },
    })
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

fn world_distance_in_target(distance: f32, world_to_target_scale: f32) -> f32 {
    let distance = finite_nonnegative(distance, 0.0);
    let scale = finite_nonnegative(world_to_target_scale, 0.0);
    let target_distance = distance * scale;
    if target_distance.is_finite() {
        target_distance
    } else {
        f32::MAX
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
    F: FnMut(
        &mut C,
        &RoutedOccluder,
        LightPassGeometry,
    ) -> Result<Option<Rect>, String>,
{
    let contribution = plan.contribution;
    let mut lighting_succeeded = true;

    for light in &plan.lights {
        if !light_has_contribution(light.kind) || light.settings.intensity <= 0.0 {
            continue;
        }
        let geometry = light_pass_geometry(light.kind);
        let params = light_pass_params(*light);

        let visibility_mask = if let Some(occlusion_set) = plan
            .occlusion_set_for_light(LightSourceId {
                entity: light.entity,
                kind: light.kind.source_kind(),
            })
            .filter(|set| set.occluders.iter().any(|occluder| occluder.occlusion > 0.0))
        {
            match render_system.draw_visibility_mask(
                ctx,
                contribution,
                &occlusion_set.occluders,
                geometry,
                pixel_grid_cull_padding(params),
                light.shadow_fade_strength,
                |ctx, occluder, geometry| draw_occluders(ctx, occluder, geometry),
            ) {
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
            let result = render_system.apply_light(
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
            Err(error) => match light_failure_action(used_visibility_mask) {
                LightFailureAction::SkipLight => {
                    render_system.report_visibility_mask_failure(
                        contribution,
                        light.entity,
                        &error,
                    );
                }
                LightFailureAction::AbortLighting => {
                    RenderSystem::report_pass_failure(&error);
                    lighting_succeeded = false;
                    break;
                }
            },
        }
    }

    (illumination_source, lighting_succeeded)
}

fn light_has_contribution(kind: RoutedLightKind) -> bool {
    match kind {
        RoutedLightKind::Point { radius, .. }
        | RoutedLightKind::Spot { range: radius, .. }
        | RoutedLightKind::Area { range: radius, .. } => radius > 0.0,
        RoutedLightKind::Directional { .. } => true,
    }
}

fn light_pass_geometry(kind: RoutedLightKind) -> LightPassGeometry {
    match kind {
        RoutedLightKind::Point {
            center,
            radius,
            attenuation,
        } => LightPassGeometry::Point {
            center: [center.x, center.y],
            radius,
            attenuation,
        },
        RoutedLightKind::Spot {
            origin,
            direction,
            range,
            attenuation,
            inner_angle_radians,
            outer_angle_radians,
        } => LightPassGeometry::Spot {
            origin: [origin.x, origin.y],
            direction: [direction.x, direction.y],
            range,
            attenuation,
            inner_angle_radians,
            outer_angle_radians,
        },
        RoutedLightKind::Directional { direction } => LightPassGeometry::Directional {
            direction: [direction.x, direction.y],
        },
        RoutedLightKind::Area {
            center,
            width,
            height,
            rotation_radians,
            range,
            attenuation,
        } => LightPassGeometry::Area {
            center: [center.x, center.y],
            width,
            height,
            rotation_radians,
            range,
            attenuation,
        },
    }
}

const PIXEL_GRID_CULL_PADDING_SCALE: f32 = FRAC_1_SQRT_2;

fn pixel_grid_cull_padding(params: LightPassParams) -> f32 {
    if params.pixelated {
        params.pixel_size.max(1.0) * PIXEL_GRID_CULL_PADDING_SCALE
    } else {
        0.0
    }
}

fn light_pass_params(light: RoutedLight) -> LightPassParams {
    LightPassParams {
        geometry: light_pass_geometry(light.kind),
        color: [
            light.settings.color.x,
            light.settings.color.y,
            light.settings.color.z,
        ],
        intensity: light.settings.intensity,
        pixelated: light.settings.style == LightStyle::Pixel,
        pixel_size: light.pixel_size,
        pixel_grid_origin: light.pixel_grid_origin,
        shadow_softness: light.shadow_softness_pixels,
        shadow_strength: light.shadow.strength,
    }
}

#[cfg(test)]
mod tests {
    use super::{PIXEL_GRID_CULL_PADDING_SCALE, light_pass_geometry, pixel_grid_cull_padding};
    use crate::rendering::room_layer_rendering::RoutedLightKind;
    use bishop::prelude::{LightPassGeometry, LightPassParams, Vec2};

    #[test]
    fn pixelated_lights_expand_visibility_culling_bounds() {
        let params = LightPassParams {
            geometry: LightPassGeometry::Point {
                center: [0.0, 0.0],
                radius: 20.0,
                attenuation: 1.0,
            },
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
            pixelated: true,
            pixel_size: 8.0,
            pixel_grid_origin: [0.0, 0.0],
            shadow_softness: 4.0,
            shadow_strength: 1.0,
        };

        assert_eq!(
            pixel_grid_cull_padding(params),
            params.pixel_size * PIXEL_GRID_CULL_PADDING_SCALE,
        );
        assert_eq!(
            pixel_grid_cull_padding(LightPassParams {
                pixelated: false,
                ..params
            }),
            0.0,
        );
    }

    #[test]
    fn directional_geometry_contains_only_direction_and_is_distinct_from_spot() {
        let directional_geometry = light_pass_geometry(RoutedLightKind::Directional {
            direction: Vec2::new(0.0, 1.0),
        });
        let spot_geometry = light_pass_geometry(RoutedLightKind::Spot {
            origin: Vec2::ZERO,
            direction: Vec2::new(0.0, 1.0),
            range: 96.0,
            attenuation: 1.5,
            inner_angle_radians: 0.25,
            outer_angle_radians: 0.75,
        });

        assert!(matches!(
            directional_geometry,
            LightPassGeometry::Directional { direction: [0.0, 1.0] },
        ));
        assert_ne!(directional_geometry, spot_geometry);
    }
}
