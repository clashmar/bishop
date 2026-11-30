use super::{
    LayerLightingBuffer, LightingFailure, LightingFallback, LightFailureAction,
    LightSourceId, LightSourceKind, RoomLightingContribution, GlowPassParams, GlowVisual,
    RoutedGlow, RoutedLight, RoutedLightKind, alternate_lighting_buffer,
    build_room_lighting_plan, fallback_for_lighting_failure, light_failure_action,
    route_occluders_to_lights,
};
use crate::ecs::{Ecs, Entity, LightSettings, LightingLayerScope, ShadowSettings};
use crate::rendering::occlusion::{CollectedOccluder, OccluderRenderSource};
use bishop::prelude::Rect;
use crate::worlds::RoomLayer;

fn new_entity(ecs: &mut Ecs) -> Entity {
    ecs.create_entity().finish()
}

fn routed_glow(entity: Entity, owner_layer: RoomLayer, scope: LightingLayerScope) -> RoutedGlow {
    RoutedGlow {
        entity,
        owner_layer,
        scope,
        params: GlowPassParams::default(),
        source: GlowVisual::default(),
    }
}

fn routed_occluder(
    entity: Entity,
    owner_layer: RoomLayer,
    scope: LightingLayerScope,
) -> CollectedOccluder {
    CollectedOccluder {
        entity,
        owner_layer,
        scope,
        source: OccluderRenderSource::TileCell {
            bounds: Rect::new(0.0, 0.0, 16.0, 16.0),
        },
    }
}

fn routed_light(entity: Entity, owner_layer: RoomLayer, scope: LightingLayerScope) -> RoutedLight {
    RoutedLight {
        entity,
        owner_layer,
        settings: LightSettings {
            layer_scope: scope,
            ..Default::default()
        },
        pixel_size: 1.0,
        pixel_grid_origin: [0.0, 0.0],
        shadow: ShadowSettings::default(),
        shadow_softness_pixels: 0.0,
        kind: RoutedLightKind::Point {
            center: bishop::prelude::Vec2::ZERO,
            radius: 8.0,
            attenuation: 1.0,
        },
    }
}

fn point_light_id(entity: Entity) -> LightSourceId {
    LightSourceId {
        entity,
        kind: LightSourceKind::Point,
    }
}

#[test]
fn room_lighting_plan_keeps_background_and_visible_layer_order() {
    let visible_layers = [RoomLayer::Back, RoomLayer::Front];
    let plan = build_room_lighting_plan(&visible_layers, &[], &[], false);

    assert_eq!(
        plan.iter().map(|entry| entry.contribution).collect::<Vec<_>>(),
        vec![
            RoomLightingContribution::Background,
            RoomLightingContribution::Layer(RoomLayer::Back),
            RoomLightingContribution::Layer(RoomLayer::Front),
        ],
    );
    assert!(plan.iter().all(|entry| entry.lights.is_empty()));
    assert!(plan.iter().all(|entry| entry.glows.is_empty()));
}

#[test]
fn room_lighting_plan_routes_visible_lights_to_flat_background() {
    let mut ecs = Ecs::default();
    let back_owning = new_entity(&mut ecs);
    let back_cross_layer = new_entity(&mut ecs);
    let front_owning = new_entity(&mut ecs);
    let lights = [
        routed_light(back_owning, RoomLayer::Back, LightingLayerScope::OwningLayer),
        routed_light(back_cross_layer, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
        routed_light(front_owning, RoomLayer::Front, LightingLayerScope::OwningLayer),
    ];

    let plan = build_room_lighting_plan(&[RoomLayer::Back, RoomLayer::Front], &lights, &[], false);
    assert_eq!(
        plan[0].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![back_owning, back_cross_layer, front_owning],
        "the unlayered background receives all lights from visible owner layers",
    );

    let front_only_plan = build_room_lighting_plan(&[RoomLayer::Front], &lights, &[], false);
    assert_eq!(
        front_only_plan[0].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![front_owning],
        "lights owned by hidden layers do not illuminate the background",
    );
    assert_eq!(
        front_only_plan[1].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![front_owning],
        "the owning-layer scope remains unchanged for the front layer",
    );
}

#[test]
fn room_lighting_plan_routes_directional_lights_to_background_and_authored_layer() {
    let mut ecs = Ecs::default();
    let directional_entity = new_entity(&mut ecs);
    let directional_light = RoutedLight {
        kind: RoutedLightKind::Directional {
            origin: bishop::prelude::Vec2::ZERO,
            direction: bishop::prelude::Vec2::X,
            range: 64.0,
            attenuation: 1.0,
            inner_angle_radians: 20.0_f32.to_radians(),
            outer_angle_radians: 40.0_f32.to_radians(),
        },
        ..routed_light(
            directional_entity,
            RoomLayer::Front,
            LightingLayerScope::OwningLayer,
        )
    };

    let plan = build_room_lighting_plan(&[RoomLayer::Front], &[directional_light], &[], false);

    assert_eq!(
        plan[0].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![directional_entity],
        "background contribution receives visible directional sources",
    );
    assert_eq!(
        plan[1].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![directional_entity],
        "directional source also reaches its authored layer",
    );
}

#[test]
fn room_lighting_plan_routes_lights_only_to_selected_visible_layers() {
    let mut ecs = Ecs::default();
    let back_only = new_entity(&mut ecs);
    let cross_layer = new_entity(&mut ecs);
    let hidden_owner = new_entity(&mut ecs);
    let visible_layers = [RoomLayer::Back, RoomLayer::Front];
    let lights = [
        routed_light(back_only, RoomLayer::Back, LightingLayerScope::OwningLayer),
        routed_light(cross_layer, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
        routed_light(hidden_owner, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
    ];

    let plan = build_room_lighting_plan(&visible_layers, &lights[..2], &[], false);

    assert_eq!(
        plan[1].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![back_only, cross_layer],
        "back receives its owning-layer light and the explicitly cross-layer light",
    );
    assert_eq!(
        plan[2].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![cross_layer],
        "front receives only the explicitly cross-layer light",
    );

    let hidden_back_plan = build_room_lighting_plan(&[RoomLayer::Front], &lights, &[], false);
    assert_eq!(hidden_back_plan.len(), 2);
    assert!(hidden_back_plan[1].lights.is_empty());
}

#[test]
fn room_lighting_plan_routes_occluders_by_visible_layer_and_scope_for_each_light() {
    let mut ecs = Ecs::default();
    let back_owning_light = new_entity(&mut ecs);
    let back_cross_layer_light = new_entity(&mut ecs);
    let front_owning_light = new_entity(&mut ecs);
    let back_owning_occluder = new_entity(&mut ecs);
    let back_cross_layer_occluder = new_entity(&mut ecs);
    let front_owning_occluder = new_entity(&mut ecs);
    let hidden_occluder = new_entity(&mut ecs);
    let visible_layers = [RoomLayer::Back, RoomLayer::Front];
    let lights = [
        routed_light(back_owning_light, RoomLayer::Back, LightingLayerScope::OwningLayer),
        routed_light(back_cross_layer_light, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
        routed_light(front_owning_light, RoomLayer::Front, LightingLayerScope::OwningLayer),
    ];
    let occluders = [
        routed_occluder(back_owning_occluder, RoomLayer::Back, LightingLayerScope::OwningLayer),
        routed_occluder(back_cross_layer_occluder, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
        routed_occluder(front_owning_occluder, RoomLayer::Front, LightingLayerScope::OwningLayer),
        routed_occluder(hidden_occluder, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
    ];
    let mut plan = build_room_lighting_plan(&visible_layers, &lights, &[], false);
    route_occluders_to_lights(&mut plan, &visible_layers, &occluders[..3]);

    assert_eq!(
        plan[0].occluders_for_light(point_light_id(back_owning_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![back_owning_occluder, back_cross_layer_occluder],
    );
    assert_eq!(
        plan[0].occluders_for_light(point_light_id(back_cross_layer_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![back_owning_occluder, back_cross_layer_occluder, front_owning_occluder],
    );
    assert_eq!(
        plan[1].occluders_for_light(point_light_id(back_owning_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![back_owning_occluder, back_cross_layer_occluder],
    );
    assert_eq!(
        plan[1].occluders_for_light(point_light_id(back_cross_layer_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![back_owning_occluder, back_cross_layer_occluder],
    );
    assert!(plan[1].occluders_for_light(point_light_id(front_owning_light)).is_empty());
    assert_eq!(
        plan[2].occluders_for_light(point_light_id(back_cross_layer_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![back_cross_layer_occluder, front_owning_occluder],
    );
    assert_eq!(
        plan[2].occluders_for_light(point_light_id(front_owning_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![back_cross_layer_occluder, front_owning_occluder],
    );

    let mut front_only_plan = build_room_lighting_plan(&[RoomLayer::Front], &lights, &[], false);
    route_occluders_to_lights(&mut front_only_plan, &[RoomLayer::Front], &occluders);
    assert_eq!(
        front_only_plan[1]
            .occluders_for_light(point_light_id(front_owning_light))
            .iter()
            .map(|occluder| occluder.entity)
            .collect::<Vec<_>>(),
        vec![front_owning_occluder],
    );
    assert!(front_only_plan[1].occluders_for_light(point_light_id(back_cross_layer_light)).is_empty());
}

#[test]
fn room_lighting_plan_routes_glows_by_visible_layer_scope() {
    let mut ecs = Ecs::default();
    let back_owning = new_entity(&mut ecs);
    let back_cross_layer = new_entity(&mut ecs);
    let front_owning = new_entity(&mut ecs);
    let glows = [
        routed_glow(back_owning, RoomLayer::Back, LightingLayerScope::OwningLayer),
        routed_glow(back_cross_layer, RoomLayer::Back, LightingLayerScope::AllVisibleLayers),
        routed_glow(front_owning, RoomLayer::Front, LightingLayerScope::OwningLayer),
    ];

    let plan = build_room_lighting_plan(
        &[RoomLayer::Back, RoomLayer::Front],
        &[],
        &glows,
        false,
    );
    let glow_entities = |index: usize| {
        plan[index]
            .glows
            .iter()
            .map(|glow| glow.entity)
            .collect::<Vec<_>>()
    };

    assert_eq!(glow_entities(0), vec![back_owning, back_cross_layer, front_owning]);
    assert_eq!(glow_entities(1), vec![back_owning, back_cross_layer]);
    assert_eq!(glow_entities(2), vec![back_cross_layer, front_owning]);

    let front_only_plan = build_room_lighting_plan(&[RoomLayer::Front], &[], &glows, false);
    assert_eq!(
        front_only_plan[0].glows.iter().map(|glow| glow.entity).collect::<Vec<_>>(),
        vec![front_owning],
        "hidden-owner emissions do not illuminate the flat background",
    );
    assert_eq!(
        front_only_plan[1].glows.iter().map(|glow| glow.entity).collect::<Vec<_>>(),
        vec![front_owning],
        "the front layer receives only its owning-layer emission",
    );
}

#[test]
fn room_lighting_plan_sorts_glow_ids_independently_of_input_order() {
    let mut ecs = Ecs::default();
    let first = new_entity(&mut ecs);
    let second = new_entity(&mut ecs);
    let glows = [
        routed_glow(second, RoomLayer::Front, LightingLayerScope::OwningLayer),
        routed_glow(first, RoomLayer::Front, LightingLayerScope::OwningLayer),
    ];

    let plan = build_room_lighting_plan(&[RoomLayer::Front], &[], &glows, false);

    assert_eq!(
        plan[1].glows.iter().map(|glow| glow.entity).collect::<Vec<_>>(),
        vec![first, second],
    );
}

#[test]
fn editor_door_ghosts_are_planned_as_an_unlit_top_overlay() {
    let mut ecs = Ecs::default();
    let glow = routed_glow(new_entity(&mut ecs), RoomLayer::Back, LightingLayerScope::AllVisibleLayers);
    let plan = build_room_lighting_plan(&[RoomLayer::Back], &[], &[glow], true);

    assert_eq!(
        plan.last().map(|entry| entry.contribution),
        Some(RoomLightingContribution::DoorGhosts),
    );
    assert!(plan.last().is_some_and(|entry| entry.lights.is_empty()));
    assert!(plan.last().is_some_and(|entry| entry.glows.is_empty()));
}

#[test]
fn point_light_passes_alternate_distinct_per_layer_buffers() {
    let mut source = LayerLightingBuffer::A;

    for _ in 0..8 {
        let destination = alternate_lighting_buffer(source);
        assert_ne!(source, destination);
        source = destination;
    }
}

#[test]
fn failed_pass_uses_complete_unlit_layer_composite_with_diagnostic() {
    let outcome = fallback_for_lighting_failure(LightingFailure::LightingPass);

    assert_eq!(outcome.fallback, LightingFallback::CompositeUnlitContributions);
    assert!(!outcome.diagnostic_code.is_empty());
}

#[test]
fn failed_shadowed_light_preserves_ambient_and_allows_later_valid_lights() {
    let mut illumination = LayerLightingBuffer::A;
    let mut lighting_aborted = false;

    match light_failure_action(true) {
        LightFailureAction::SkipLight => {}
        LightFailureAction::AbortLighting => lighting_aborted = true,
    }
    assert_eq!(illumination, LayerLightingBuffer::A, "failed shadow pass leaves ambient unchanged");

    illumination = alternate_lighting_buffer(illumination);
    assert_eq!(illumination, LayerLightingBuffer::B, "later valid lights still contribute");
    assert!(!lighting_aborted);
}

#[test]
fn failed_unshadowed_light_retains_existing_lighting_fallback() {
    assert_eq!(
        light_failure_action(false),
        LightFailureAction::AbortLighting,
    );
}

#[test]
fn failed_target_allocation_uses_direct_unlit_room_fallback_with_diagnostic() {
    for failure in [
        LightingFailure::LayerTargetAllocation,
        LightingFailure::FinalTargetAllocation,
    ] {
        let outcome = fallback_for_lighting_failure(failure);

        assert_eq!(outcome.fallback, LightingFallback::DirectUnlitRoomRender);
        assert!(!outcome.diagnostic_code.is_empty());
    }
}

#[test]
fn room_lighting_plan_sorts_light_ids_independently_of_input_order() {
    let mut ecs = Ecs::default();
    let first = new_entity(&mut ecs);
    let second = new_entity(&mut ecs);
    let lights = [
        routed_light(second, RoomLayer::Front, LightingLayerScope::OwningLayer),
        routed_light(first, RoomLayer::Front, LightingLayerScope::OwningLayer),
    ];

    let plan = build_room_lighting_plan(&[RoomLayer::Front], &lights, &[], false);

    assert_eq!(
        plan[1].lights.iter().map(|light| light.entity).collect::<Vec<_>>(),
        vec![first, second],
    );
}
