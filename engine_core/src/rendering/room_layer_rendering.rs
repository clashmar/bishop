use crate::ecs::{Entity, LightSettings, LightingLayerScope, ShadowSettings};
use crate::rendering::lighting::{GlowPassParams, GlowVisual, light_scope_affects_layer};
use crate::rendering::occlusion::{CollectedOccluder, OccluderRenderSource};
use crate::worlds::RoomLayer;
use bishop::prelude::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayerLightingBuffer {
    A,
    B,
}

pub(crate) fn alternate_lighting_buffer(source: LayerLightingBuffer) -> LayerLightingBuffer {
    match source {
        LayerLightingBuffer::A => LayerLightingBuffer::B,
        LayerLightingBuffer::B => LayerLightingBuffer::A,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LightingFailure {
    LayerTargetAllocation,
    FinalTargetAllocation,
    LightingPass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LightFailureAction {
    SkipLight,
    AbortLighting,
}

pub(crate) fn light_failure_action(has_visibility_mask: bool) -> LightFailureAction {
    if has_visibility_mask {
        LightFailureAction::SkipLight
    } else {
        LightFailureAction::AbortLighting
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LightingFallback {
    CompositeUnlitContributions,
    DirectUnlitRoomRender,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LightingFailureOutcome {
    pub(crate) fallback: LightingFallback,
    pub(crate) diagnostic_code: &'static str,
}

pub(crate) fn fallback_for_lighting_failure(failure: LightingFailure) -> LightingFailureOutcome {
    match failure {
        LightingFailure::LayerTargetAllocation => LightingFailureOutcome {
            fallback: LightingFallback::DirectUnlitRoomRender,
            diagnostic_code: "lighting_layer_target_allocation_failed",
        },
        LightingFailure::FinalTargetAllocation => LightingFailureOutcome {
            fallback: LightingFallback::DirectUnlitRoomRender,
            diagnostic_code: "lighting_final_target_allocation_failed",
        },
        LightingFailure::LightingPass => LightingFailureOutcome {
            fallback: LightingFallback::CompositeUnlitContributions,
            diagnostic_code: "lighting_pass_failed",
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RoomLightingContribution {
    Background,
    Layer(RoomLayer),
    DoorGhosts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum LightSourceKind {
    Point,
    Spot,
    Directional,
    Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct LightSourceId {
    pub(crate) entity: Entity,
    pub(crate) kind: LightSourceKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RoutedLightKind {
    Point {
        center: Vec2,
        radius: f32,
        attenuation: f32,
    },
    Spot {
        origin: Vec2,
        direction: Vec2,
        range: f32,
        attenuation: f32,
        inner_angle_radians: f32,
        outer_angle_radians: f32,
    },
    Directional {
        direction: Vec2,
    },
    Area {
        center: Vec2,
        width: f32,
        height: f32,
        rotation_radians: f32,
        range: f32,
        attenuation: f32,
    },
}

impl RoutedLightKind {
    pub(crate) fn source_kind(self) -> LightSourceKind {
        match self {
            Self::Point { .. } => LightSourceKind::Point,
            Self::Spot { .. } => LightSourceKind::Spot,
            Self::Directional { .. } => LightSourceKind::Directional,
            Self::Area { .. } => LightSourceKind::Area,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoutedLight {
    pub(crate) entity: Entity,
    pub(crate) owner_layer: RoomLayer,
    pub(crate) settings: LightSettings,
    pub(crate) pixel_size: f32,
    pub(crate) pixel_grid_origin: [f32; 2],
    pub(crate) shadow: ShadowSettings,
    pub(crate) shadow_softness_pixels: f32,
    pub(crate) shadow_fade_strength: f32,
    pub(crate) kind: RoutedLightKind,
}

impl RoutedLight {
    pub(crate) fn id(self) -> LightSourceId {
        LightSourceId {
            entity: self.entity,
            kind: self.kind.source_kind(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoutedGlow {
    pub(crate) entity: Entity,
    pub(crate) owner_layer: RoomLayer,
    pub(crate) scope: LightingLayerScope,
    pub(crate) params: GlowPassParams,
    pub(crate) source: GlowVisual,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ContributionLightingPlan {
    pub(crate) contribution: RoomLightingContribution,
    pub(crate) lights: Vec<RoutedLight>,
    pub(crate) glows: Vec<RoutedGlow>,
    pub(crate) occlusion_sets: Vec<LightOcclusionSet>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoutedOccluder {
    pub(crate) entity: Entity,
    pub(crate) owner_layer: RoomLayer,
    pub(crate) occlusion: f32,
    pub(crate) self_shadow_receiver: bool,
    pub(crate) source: OccluderRenderSource,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LightOcclusionSet {
    pub(crate) light: LightSourceId,
    pub(crate) softness: f32,
    pub(crate) occluders: Vec<RoutedOccluder>,
}

impl ContributionLightingPlan {
    pub(crate) fn occlusion_set_for_light(
        &self,
        light: LightSourceId,
    ) -> Option<&LightOcclusionSet> {
        self.occlusion_sets.iter().find(|entry| entry.light == light)
    }

    #[cfg(test)]
    pub(crate) fn occluders_for_light(&self, light: LightSourceId) -> &[RoutedOccluder] {
        self.occlusion_set_for_light(light)
            .map_or(&[], |entry| entry.occluders.as_slice())
    }
}

pub(crate) fn build_room_lighting_plan(
    visible_layers: &[RoomLayer],
    lights: &[RoutedLight],
    glows: &[RoutedGlow],
    include_door_ghosts: bool,
) -> Vec<ContributionLightingPlan> {
    let mut visible_lights = lights
        .iter()
        .filter(|light| visible_layers.contains(&light.owner_layer))
        .copied()
        .collect::<Vec<_>>();
    visible_lights.sort_by_key(|light| (light.entity, light.kind.source_kind()));

    let mut visible_glows = glows
        .iter()
        .filter(|glow| visible_layers.contains(&glow.owner_layer))
        .cloned()
        .collect::<Vec<_>>();
    visible_glows.sort_by_key(|glow| glow.entity);

    let mut plan = Vec::with_capacity(visible_layers.len() + 1);
    let background_lights = visible_lights.iter().copied().collect::<Vec<_>>();
    let background_occlusion_sets = background_lights
        .iter()
        .map(|light| LightOcclusionSet {
            light: light.id(),
            softness: light.shadow.softness,
            occluders: Vec::new(),
        })
        .collect();
    plan.push(ContributionLightingPlan {
        contribution: RoomLightingContribution::Background,
        lights: background_lights,
        glows: visible_glows.clone(),
        occlusion_sets: background_occlusion_sets,
    });

    for &target_layer in visible_layers {
        let lights = visible_lights
            .iter()
            .filter(|light| {
                light_scope_affects_layer(
                    light.settings.layer_scope,
                    light.owner_layer,
                    target_layer,
                    visible_layers,
                )
            })
            .copied()
            .collect::<Vec<_>>();
        let routed_glows = visible_glows
            .iter()
            .filter(|glow| {
                light_scope_affects_layer(
                    glow.scope,
                    glow.owner_layer,
                    target_layer,
                    visible_layers,
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        let occlusion_sets = lights
            .iter()
            .map(|light| LightOcclusionSet {
                light: light.id(),
                softness: light.shadow.softness,
                occluders: Vec::new(),
            })
            .collect();
        plan.push(ContributionLightingPlan {
            contribution: RoomLightingContribution::Layer(target_layer),
            lights,
            glows: routed_glows,
            occlusion_sets,
        });
    }

    if include_door_ghosts {
        plan.push(ContributionLightingPlan {
            contribution: RoomLightingContribution::DoorGhosts,
            lights: Vec::new(),
            glows: Vec::new(),
            occlusion_sets: Vec::new(),
        });
    }

    plan
}

pub(crate) fn route_occluders_to_lights(
    plan: &mut [ContributionLightingPlan],
    visible_layers: &[RoomLayer],
    occluders: &[CollectedOccluder],
) {
    for contribution in plan {
        for light in &contribution.lights {
            let target_layers: Vec<_> = match contribution.contribution {
                RoomLightingContribution::Background => visible_layers
                    .iter()
                    .copied()
                    .filter(|target_layer| {
                        light_scope_affects_layer(
                            light.settings.layer_scope,
                            light.owner_layer,
                            *target_layer,
                            visible_layers,
                        )
                    })
                    .collect(),
                RoomLightingContribution::Layer(target_layer) => {
                    if light_scope_affects_layer(
                        light.settings.layer_scope,
                        light.owner_layer,
                        target_layer,
                        visible_layers,
                    ) {
                        vec![target_layer]
                    } else {
                        Vec::new()
                    }
                }
                RoomLightingContribution::DoorGhosts => Vec::new(),
            };
            let Some(light_occlusion) = contribution
                .occlusion_sets
                .iter_mut()
                .find(|entry| entry.light == light.id())
            else {
                continue;
            };

            light_occlusion.occluders = occluders
                .iter()
                .filter(|occluder| visible_layers.contains(&occluder.owner_layer))
                .filter(|occluder| {
                    target_layers.iter().any(|target_layer| {
                        light_scope_affects_layer(
                            occluder.scope,
                            occluder.owner_layer,
                            *target_layer,
                            visible_layers,
                        )
                    })
                })
                .map(|occluder| RoutedOccluder {
                    entity: occluder.entity,
                    owner_layer: occluder.owner_layer,
                    occlusion: occluder.occlusion,
                    self_shadow_receiver: occluder.self_shadow
                        && matches!(&occluder.source, OccluderRenderSource::Alpha { .. }),
                    source: occluder.source.clone(),
                })
                .collect();
            light_occlusion.occluders.sort_by_key(|occluder| occluder.entity);
        }
    }
}

#[cfg(test)]
#[path = "tests/room_layer_rendering_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/routed_light_routing_tests.rs"]
mod routed_light_routing_tests;
