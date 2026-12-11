use super::*;
use bishop::{material::EmissionPassParams, vec2, vec3, Camera2D};
use crate::ecs::{Glow, PointLight, LightingLayerScope, Sprite, SpriteId, Transform};
use crate::rendering::test_support::{render_state, room_visibility_context};
use crate::worlds::test_utils::make_room;
use crate::worlds::{BackRoomLayer, RoomId, World, WorldId};

#[test]
fn emission_params_preserve_routed_target_pixel_settings() {
    let room_id = RoomId(1);
    let world = World::from_rooms(
        WorldId(0),
        String::new(),
        vec![make_room(Some(1), 0.0, 0.0, 4.0, 4.0)],
        16.0,
    );
    let mut glow = Glow::default();
    glow.settings.color = vec3(0.2, 0.5, 0.9);
    glow.settings.intensity = 3.5;
    glow.halo_spread = 4.0;
    glow.settings.style = LightStyle::Pixel;
    glow.settings.pixel_size = 2;
    let mut ecs = Ecs::default();
    ecs.create_entity()
        .with(Transform {
            position: vec2(8.0, 16.0),
            ..Default::default()
        })
        .with(Sprite { sprite: SpriteId(17) })
        .with(glow)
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
    let camera = Camera2D::new(Vec2::ZERO, vec2(0.5, 0.5));
    let pixel_grid_origin = camera.world_to_screen(Vec2::ZERO, 128.0, 128.0);
    let scale = target_pixels_per_world_unit(&camera, 128.0, 128.0);
    let routed = prepare_routed_glows(
        &camera,
        128.0,
        128.0,
        scale,
        pixel_grid_origin,
        &[RoomLayer::Front],
        &layer_maps,
    );
    let routed = routed.first().expect("visible emitter should be routed");
    let params = EmissionPassParams::from(routed.params);

    assert_eq!(params.color, [0.2, 0.5, 0.9]);
    assert_eq!(params.intensity, 3.5);
    assert_eq!(params.halo_spread, 128.0);
    assert!(params.pixelated);
    assert_eq!(params.pixel_size, 64.0);
    assert_eq!(params.pixel_grid_origin, [64.0, 64.0]);
}

#[test]
fn glow_culling_keeps_offscreen_source_when_halo_reaches_view() {
    let camera = Camera2D::new(Vec2::ZERO, vec2(0.5, 0.5));
    let source = Rect::new(-2.5, 0.0, 0.25, 0.25);

    assert!(glow_source_visible_with_halo(&camera, source, 20.0, 128.0, 128.0));
    assert!(!glow_source_visible_with_halo(&camera, source, 0.0, 128.0, 128.0));
}

#[test]
fn pixel_light_grid_scales_with_editor_camera_zoom() {
    let zoomed_out = Camera2D::new(Vec2::ZERO, vec2(0.5, 0.5));
    let zoomed_in = Camera2D::new(Vec2::ZERO, vec2(2.0, 2.0));

    assert_eq!(target_pixels_per_world_unit(&zoomed_out, 128.0, 128.0), 32.0);
    assert_eq!(target_pixels_per_world_unit(&zoomed_in, 128.0, 128.0), 128.0);
}

#[test]
fn point_light_layer_scope_respects_visible_layers_and_owner_layer() {
    let owner_layer = RoomLayer::Back;
    let visible = visible_layers_for_state(
        &RoomLayers {
            back: Some(BackRoomLayer {
                composition_mode: LayerCompositionMode::DollsHouse,
                ..Default::default()
            }),
        },
        render_state(RoomLayer::Front),
    );
    let owning_layer_light = PointLight::default();
    let all_visible_light = PointLight {
        settings: crate::ecs::LightSettings {
            layer_scope: LightingLayerScope::AllVisibleLayers,
            ..Default::default()
        },
        ..Default::default()
    };

    assert!(point_light_affects_layer(
        &owning_layer_light,
        owner_layer,
        RoomLayer::Back,
        &visible.ordered_layers,
    ));
    assert!(!point_light_affects_layer(
        &owning_layer_light,
        owner_layer,
        RoomLayer::Front,
        &visible.ordered_layers,
    ));
    assert!(point_light_affects_layer(
        &all_visible_light,
        owner_layer,
        RoomLayer::Front,
        &visible.ordered_layers,
    ));

    let hidden_back = visible_layers_for_state(
        &RoomLayers {
            back: Some(BackRoomLayer::default()),
        },
        render_state(RoomLayer::Front),
    );
    assert!(!point_light_affects_layer(
        &all_visible_light,
        owner_layer,
        RoomLayer::Back,
        &hidden_back.ordered_layers,
    ));
}
