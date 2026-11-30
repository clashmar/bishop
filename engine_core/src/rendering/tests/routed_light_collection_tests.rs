use super::*;
use crate::ecs::{
    AreaLight, DirectionalLight, LightSettings, PointLight, ShadowSettings, SpotLight, Transform,
};
use crate::rendering::lighting::CollectedLightSource;
use crate::rendering::test_support::room_visibility_context;
use crate::worlds::test_utils::make_room;
use crate::worlds::{RoomId, RoomLayer, World, WorldId};
use bishop::prelude::{Camera2D, vec2, vec3, Vec2};
use std::collections::HashMap;

#[test]
fn prepare_routed_lights_normalizes_common_settings_and_rejects_invalid_geometry() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 8.0, 8.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    ecs.create_entity()
        .with(Transform::default())
        .with(PointLight {
            settings: LightSettings {
                color: vec3(f32::NAN, 2.0, -1.0),
                intensity: f32::NAN,
                pixel_size: 0,
                ..Default::default()
            },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();
    ecs.create_entity()
        .with(Transform::default())
        .with(SpotLight {
            range: 0.0,
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let camera = Camera2D::new(Vec2::ZERO, vec2(0.25, 0.25));
    let routed = prepare_routed_lights(
        &camera,
        128.0,
        128.0,
        target_pixels_per_world_unit(&camera, 128.0, 128.0),
        camera.world_to_screen(Vec2::ZERO, 128.0, 128.0),
        &[RoomLayer::Front],
        &layer_maps,
    );

    assert_eq!(routed.len(), 1);
    assert_eq!(routed[0].settings.color, vec3(1.0, 1.0, 0.0));
    assert_eq!(routed[0].settings.intensity, 1.0);
    assert_eq!(routed[0].settings.pixel_size, 1);
}

#[test]
fn prepare_routed_lights_scales_shadow_softness_to_target_pixels() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 8.0, 8.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    ecs.create_entity()
        .with(Transform::default())
        .with(PointLight {
            shadow: ShadowSettings { softness: 4.0 },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
    );
    let camera = Camera2D::new(Vec2::ZERO, vec2(0.25, 0.25));
    let scale = target_pixels_per_world_unit(&camera, 128.0, 128.0);
    let routed = prepare_routed_lights(
        &camera,
        128.0,
        128.0,
        scale,
        camera.world_to_screen(Vec2::ZERO, 128.0, 128.0),
        &[RoomLayer::Front],
        &layer_maps,
    );

    assert_eq!(routed.len(), 1);
    assert_eq!(routed[0].shadow.softness, 4.0);
    assert_eq!(routed[0].shadow_softness_pixels, 4.0 * scale);
}

#[test]
fn collect_interpolated_room_layer_maps_collects_each_light_kind_with_transformed_geometry() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 8.0, 8.0)],
        16.0,
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            position: vec2(10.0, 8.0),
            z: 2,
            ..Default::default()
        })
        .with(PointLight {
            offset: vec2(3.0, -1.0),
            ..Default::default()
        })
        .with(SpotLight {
            offset: vec2(-2.0, 4.0),
            direction: vec2(0.0, 2.0),
            ..Default::default()
        })
        .with(DirectionalLight {
            direction: vec2(3.0, 4.0),
            ..Default::default()
        })
        .with(AreaLight {
            offset: vec2(1.0, 2.0),
            width: 12.0,
            height: 20.0,
            rotation_degrees: 30.0,
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Back)
        .finish();
    let previous_positions = HashMap::from([(entity, vec2(2.0, 4.0))]);

    let layer_maps = collect_interpolated_room_layer_maps(
        &ecs,
        &room_visibility_context(&world, room_id),
        &SpriteManager::default(),
        0.5,
        Some(&previous_positions),
        None,
    );
    let collected = &layer_maps
        .for_layer(RoomLayer::Back)
        .get(&2)
        .expect("all light sources share the entity depth")
        .lighting
        .lights;

    assert_eq!(collected.len(), 4);
    assert!(collected.iter().all(|light| light.entity == entity));

    match collected[0].source {
        CollectedLightSource::Point { center, .. } => assert_eq!(center, vec2(9.0, 5.0)),
        _ => panic!("point light should sort first for an entity"),
    }
    match collected[1].source {
        CollectedLightSource::Spot {
            origin, direction, ..
        } => {
            assert_eq!(origin, vec2(4.0, 10.0));
            assert_eq!(direction, Vec2::Y);
        }
        _ => panic!("spot light should sort second for an entity"),
    }
    match collected[2].source {
        CollectedLightSource::Directional { origin, direction, .. } => {
            assert_eq!(origin, vec2(6.0, 6.0));
            assert_eq!(direction, vec2(0.6, 0.8));
        }
        _ => panic!("directional light should sort third for an entity"),
    }
    match collected[3].source {
        CollectedLightSource::Area { center, light } => {
            assert_eq!(center, vec2(7.0, 8.0));
            assert_eq!((light.width, light.height, light.rotation_degrees), (12.0, 20.0, 30.0));
        }
        _ => panic!("area light should sort fourth for an entity"),
    }

    let mut camera = Camera2D::new(Vec2::ZERO, vec2(0.25, 0.25));
    camera.rotation = 0.25;
    let scale = target_pixels_per_world_unit(&camera, 128.0, 128.0);
    let pixel_grid_origin = camera.world_to_screen(Vec2::ZERO, 128.0, 128.0);
    let screen_direction = |direction: Vec2| {
        let origin = camera.world_to_screen(Vec2::ZERO, 128.0, 128.0);
        let endpoint = camera.world_to_screen(direction, 128.0, 128.0);
        let delta = endpoint - origin;
        delta / delta.length()
    };
    let routed = prepare_routed_lights(
        &camera,
        128.0,
        128.0,
        scale,
        pixel_grid_origin,
        &[RoomLayer::Back],
        &layer_maps,
    );

    assert_eq!(routed.len(), 4);
    match routed[0].kind {
        crate::rendering::room_layer_rendering::RoutedLightKind::Point { center, .. } => {
            assert_eq!(center, camera.world_to_screen(vec2(9.0, 5.0), 128.0, 128.0));
        }
        _ => panic!("point light should route first for an entity"),
    }
    match routed[1].kind {
        crate::rendering::room_layer_rendering::RoutedLightKind::Spot {
            origin,
            direction,
            range,
            ..
        } => {
            assert_eq!(origin, camera.world_to_screen(vec2(4.0, 10.0), 128.0, 128.0));
            assert_eq!(direction, screen_direction(Vec2::Y));
            assert_eq!(range, 64.0 * scale);
        }
        _ => panic!("spot light should route second for an entity"),
    }
    match routed[2].kind {
        crate::rendering::room_layer_rendering::RoutedLightKind::Directional {
            origin,
            direction,
            range,
            attenuation,
            inner_angle_radians,
            outer_angle_radians,
        } => {
            assert_eq!(origin, camera.world_to_screen(vec2(6.0, 6.0), 128.0, 128.0));
            assert!((direction - screen_direction(vec2(0.6, 0.8))).length() < 1.0e-5);
            assert_eq!(range, 64.0 * scale);
            assert_eq!(attenuation, 1.0);
            assert_eq!(inner_angle_radians, 20.0_f32.to_radians());
            assert_eq!(outer_angle_radians, 40.0_f32.to_radians());
        }
        _ => panic!("directional light should route third for an entity"),
    }
    match routed[3].kind {
        crate::rendering::room_layer_rendering::RoutedLightKind::Area {
            center,
            width,
            height,
            rotation_radians,
            ..
        } => {
            assert_eq!(center, camera.world_to_screen(vec2(7.0, 8.0), 128.0, 128.0));
            assert_eq!(width, 12.0 * scale);
            assert_eq!(height, 20.0 * scale);
            let world_area_axis = vec2(30.0_f32.to_radians().cos(), 30.0_f32.to_radians().sin());
            let screen_area_axis = screen_direction(world_area_axis);
            assert_eq!(rotation_radians, screen_area_axis.y.atan2(screen_area_axis.x));
        }
        _ => panic!("area light should route fourth for an entity"),
    }
}
