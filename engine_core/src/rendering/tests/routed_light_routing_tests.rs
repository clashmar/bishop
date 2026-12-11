use super::{
    ContributionLightingPlan, LightSourceId, LightSourceKind, RoutedLight, RoutedLightKind,
    build_room_lighting_plan, route_occluders_to_lights,
};
use crate::ecs::{Ecs, Entity, LightSettings, LightingLayerScope, ShadowSettings, Shape2D, SpriteId};
use crate::rendering::occlusion::{CollectedOccluder, OccluderRenderSource};
use crate::worlds::RoomLayer;
use bishop::prelude::{Rect, Vec2};

fn new_entity(ecs: &mut Ecs) -> Entity {
    ecs.create_entity().finish()
}

fn routed_light(
    entity: Entity,
    owner_layer: RoomLayer,
    scope: LightingLayerScope,
    softness: f32,
    kind: RoutedLightKind,
) -> RoutedLight {
    RoutedLight {
        entity,
        owner_layer,
        settings: LightSettings {
            layer_scope: scope,
            ..Default::default()
        },
        pixel_size: 1.0,
        pixel_grid_origin: [0.0, 0.0],
        shadow: ShadowSettings {
            softness,
            ..ShadowSettings::default()
        },
        shadow_softness_pixels: 0.0,
        shadow_fade_strength: 0.0,
        kind,
    }
}

fn routed_occluder(
    entity: Entity,
    owner_layer: RoomLayer,
    scope: LightingLayerScope,
    self_shadow: bool,
) -> CollectedOccluder {
    CollectedOccluder {
        entity,
        owner_layer,
        scope,
        occlusion: 0.35,
        self_shadow,
        source: OccluderRenderSource::TileCell {
            bounds: Rect::new(0.0, 0.0, 16.0, 16.0),
        },
    }
}

fn light_entities(plan: &ContributionLightingPlan) -> Vec<Entity> {
    plan.lights.iter().map(|light| light.entity).collect()
}

#[test]
fn self_shadow_receiver_is_enabled_only_for_displayed_alpha_occluders() {
    let mut ecs = Ecs::default();
    let light_entity = new_entity(&mut ecs);
    let alpha_entity = new_entity(&mut ecs);
    let tile_entity = new_entity(&mut ecs);
    let geometry_entity = new_entity(&mut ecs);
    let light = routed_light(
        light_entity,
        RoomLayer::Front,
        LightingLayerScope::OwningLayer,
        0.0,
        RoutedLightKind::Point {
            center: Vec2::new(8.0, 8.0),
            radius: 32.0,
            attenuation: 1.0,
        },
    );
    let occluders = [
        CollectedOccluder {
            entity: alpha_entity,
            owner_layer: RoomLayer::Front,
            scope: LightingLayerScope::OwningLayer,
            occlusion: 1.0,
            self_shadow: true,
            source: OccluderRenderSource::Alpha {
                sprite_id: SpriteId(1),
                source_rect: Rect::new(0.0, 0.0, 8.0, 8.0),
                destination: Rect::new(0.0, 0.0, 8.0, 8.0),
                flip_x: false,
            },
        },
        CollectedOccluder {
            entity: tile_entity,
            owner_layer: RoomLayer::Front,
            scope: LightingLayerScope::OwningLayer,
            occlusion: 1.0,
            self_shadow: true,
            source: OccluderRenderSource::TileCell {
                bounds: Rect::new(16.0, 0.0, 8.0, 8.0),
            },
        },
        CollectedOccluder {
            entity: geometry_entity,
            owner_layer: RoomLayer::Front,
            scope: LightingLayerScope::OwningLayer,
            occlusion: 1.0,
            self_shadow: true,
            source: OccluderRenderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 8.0,
                    height: 8.0,
                },
                top_left: Vec2::new(32.0, 0.0),
            },
        },
    ];
    let visible_layers = [RoomLayer::Front];
    let mut plan = build_room_lighting_plan(&visible_layers, &[light], &[], false);
    route_occluders_to_lights(&mut plan, &visible_layers, &occluders);

    let routed = plan[0]
        .occluders_for_light(LightSourceId {
            entity: light_entity,
            kind: LightSourceKind::Point,
        });
    assert_eq!(routed.len(), 3);
    assert!(routed[0].self_shadow_receiver);
    assert!(!routed[1].self_shadow_receiver);
    assert!(!routed[2].self_shadow_receiver);
}

#[test]
fn routed_light_kinds_keep_deterministic_layer_and_occluder_associations() {
    let mut ecs = Ecs::default();
    let point = new_entity(&mut ecs);
    let spot = new_entity(&mut ecs);
    let directional = new_entity(&mut ecs);
    let area = new_entity(&mut ecs);
    let lights = [
        routed_light(
            area,
            RoomLayer::Front,
            LightingLayerScope::AllVisibleLayers,
            4.0,
            RoutedLightKind::Area {
                center: Vec2::new(24.0, 8.0),
                width: 12.0,
                height: 20.0,
                rotation_radians: 0.5,
                range: 64.0,
                attenuation: 1.0,
            },
        ),
        routed_light(
            directional,
            RoomLayer::Front,
            LightingLayerScope::OwningLayer,
            3.0,
            RoutedLightKind::Directional {
                direction: Vec2::new(0.0, 1.0),
            },
        ),
        routed_light(
            spot,
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            2.0,
            RoutedLightKind::Spot {
                origin: Vec2::new(8.0, 8.0),
                direction: Vec2::new(1.0, 0.0),
                range: 48.0,
                attenuation: 0.75,
                inner_angle_radians: 0.25,
                outer_angle_radians: 0.5,
            },
        ),
        routed_light(
            point,
            RoomLayer::Back,
            LightingLayerScope::OwningLayer,
            1.0,
            RoutedLightKind::Point {
                center: Vec2::new(4.0, 4.0),
                radius: 32.0,
                attenuation: 1.0,
            },
        ),
    ];
    let visible_layers = [RoomLayer::Back, RoomLayer::Front];
    let occluders = [
        routed_occluder(
            new_entity(&mut ecs),
            RoomLayer::Back,
            LightingLayerScope::OwningLayer,
            false,
        ),
        routed_occluder(
            new_entity(&mut ecs),
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            true,
        ),
        routed_occluder(
            new_entity(&mut ecs),
            RoomLayer::Front,
            LightingLayerScope::OwningLayer,
            false,
        ),
    ];
    let mut plan = build_room_lighting_plan(&visible_layers, &lights, &[], false);
    route_occluders_to_lights(&mut plan, &visible_layers, &occluders);

    assert_eq!(light_entities(&plan[0]), vec![point, spot, directional, area]);
    assert_eq!(light_entities(&plan[1]), vec![point, spot, area]);
    assert_eq!(light_entities(&plan[2]), vec![spot, directional, area]);

    for (light_entity, kind, softness, expected_occluders) in [
        (point, LightSourceKind::Point, 1.0, vec![occluders[0].entity, occluders[1].entity]),
        (
            spot,
            LightSourceKind::Spot,
            2.0,
            vec![occluders[0].entity, occluders[1].entity, occluders[2].entity],
        ),
        (
            directional,
            LightSourceKind::Directional,
            3.0,
            vec![occluders[1].entity, occluders[2].entity],
        ),
        (
            area,
            LightSourceKind::Area,
            4.0,
            vec![occluders[0].entity, occluders[1].entity, occluders[2].entity],
        ),
    ] {
        let set = plan[0]
            .occlusion_set_for_light(LightSourceId {
                entity: light_entity,
                kind,
            })
            .expect("every routed source has an occlusion set");
        assert_eq!(set.softness, softness);
        assert!(set.occluders.iter().all(|occluder| occluder.occlusion == 0.35));
        for routed in &set.occluders {
            let source = occluders
                .iter()
                .find(|occluder| occluder.entity == routed.entity)
                .expect("routed occluder should have an authored source");
            assert_eq!(
                routed.self_shadow_receiver,
                source.self_shadow
                    && matches!(&source.source, OccluderRenderSource::Alpha { .. }),
            );
        }
        assert_eq!(
            set.occluders
                .iter()
                .map(|occluder| occluder.entity)
                .collect::<Vec<_>>(),
            expected_occluders,
        );
    }
}

#[test]
fn co_located_light_kinds_keep_separate_occlusion_sets_and_softness() {
    let mut ecs = Ecs::default();
    let entity = new_entity(&mut ecs);
    let lights = [
        routed_light(
            entity,
            RoomLayer::Back,
            LightingLayerScope::OwningLayer,
            0.25,
            RoutedLightKind::Point {
                center: Vec2::ZERO,
                radius: 16.0,
                attenuation: 1.0,
            },
        ),
        routed_light(
            entity,
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            0.5,
            RoutedLightKind::Spot {
                origin: Vec2::ZERO,
                direction: Vec2::X,
                range: 24.0,
                attenuation: 1.0,
                inner_angle_radians: 0.2,
                outer_angle_radians: 0.4,
            },
        ),
        routed_light(
            entity,
            RoomLayer::Back,
            LightingLayerScope::OwningLayer,
            0.75,
            RoutedLightKind::Directional {
                direction: Vec2::Y,
            },
        ),
        routed_light(
            entity,
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            1.0,
            RoutedLightKind::Area {
                center: Vec2::ZERO,
                width: 16.0,
                height: 16.0,
                rotation_radians: 0.0,
                range: 24.0,
                attenuation: 1.0,
            },
        ),
    ];
    let visible_layers = [RoomLayer::Back, RoomLayer::Front];
    let plan = build_room_lighting_plan(&visible_layers, &lights, &[], false);

    assert_eq!(plan[0].lights.len(), 4);
    for (kind, softness) in [
        (LightSourceKind::Point, 0.25),
        (LightSourceKind::Spot, 0.5),
        (LightSourceKind::Directional, 0.75),
        (LightSourceKind::Area, 1.0),
    ] {
        let set = plan[0]
            .occlusion_set_for_light(LightSourceId { entity, kind })
            .expect("light kind distinguishes co-located sources");
        assert_eq!(set.softness, softness);
    }

    let front_light_kinds = plan[2]
        .lights
        .iter()
        .map(|light| light.kind.source_kind())
        .collect::<Vec<_>>();
    assert_eq!(
        front_light_kinds,
        vec![LightSourceKind::Spot, LightSourceKind::Area],
    );
}

#[test]
fn routed_lights_drop_hidden_owners_for_every_source_kind() {
    let mut ecs = Ecs::default();
    let hidden_entities = [
        new_entity(&mut ecs),
        new_entity(&mut ecs),
        new_entity(&mut ecs),
        new_entity(&mut ecs),
    ];
    let hidden_lights = [
        routed_light(
            hidden_entities[0],
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            0.0,
            RoutedLightKind::Point {
                center: Vec2::ZERO,
                radius: 8.0,
                attenuation: 1.0,
            },
        ),
        routed_light(
            hidden_entities[1],
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            0.0,
            RoutedLightKind::Spot {
                origin: Vec2::ZERO,
                direction: Vec2::X,
                range: 8.0,
                attenuation: 1.0,
                inner_angle_radians: 0.2,
                outer_angle_radians: 0.4,
            },
        ),
        routed_light(
            hidden_entities[2],
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            0.0,
            RoutedLightKind::Directional {
                direction: Vec2::X,
            },
        ),
        routed_light(
            hidden_entities[3],
            RoomLayer::Back,
            LightingLayerScope::AllVisibleLayers,
            0.0,
            RoutedLightKind::Area {
                center: Vec2::ZERO,
                width: 16.0,
                height: 16.0,
                rotation_radians: 0.0,
                range: 8.0,
                attenuation: 1.0,
            },
        ),
    ];

    let plan = build_room_lighting_plan(&[RoomLayer::Front], &hidden_lights, &[], false);

    assert!(plan.iter().all(|contribution| contribution.lights.is_empty()));
}
