use bishop::prelude::{Rect, Vec2, vec2};
use crate::assets::SpriteManager;
use crate::ecs::{
    CurrentFrame, Ecs, Occluder, OccluderSource, Player, PlayerProxy, LightingLayerScope,
    SpriteId, TilePlacement, Transform,
};
use crate::rendering::occlusion::{OccluderRenderSource, alpha_blocks};
use crate::rendering::room_layer_draw::collect_interpolated_room_layer_maps_with_registry;
use crate::rendering::test_support::room_visibility_context;
use crate::tiles::{TileDef, TileRegistry, tile_definition_component_snapshot};
use crate::worlds::test_utils::make_room;
use crate::worlds::{RoomId, RoomLayer, World, WorldId};
use std::path::PathBuf;

fn test_world(room_position: Vec2) -> (World, RoomId) {
    let room_id = RoomId(1);
    let room = crate::worlds::Room {
        position: room_position,
        ..make_room(Some(1), 0.0, 0.0, 8.0, 8.0)
    };
    (
        World::from_rooms(WorldId(0), String::new(), vec![room], 16.0),
        room_id,
    )
}

fn collect_occluders(
    ecs: &Ecs,
    world: &World,
    room_id: RoomId,
) -> Vec<crate::rendering::occlusion::CollectedOccluder> {
    collect_occluders_with_registry(ecs, world, room_id, &TileRegistry::default())
}

fn collect_occluders_with_registry(
    ecs: &Ecs,
    world: &World,
    room_id: RoomId,
    tile_registry: &TileRegistry,
) -> Vec<crate::rendering::occlusion::CollectedOccluder> {
    let maps = collect_interpolated_room_layer_maps_with_registry(
        ecs,
        &room_visibility_context(world, room_id),
        &SpriteManager::default(),
        1.0,
        None,
        None,
        tile_registry,
    );
    maps.occluders_for_layer(RoomLayer::Front).to_vec()
}

#[test]
fn visible_alpha_occluder_resolves_current_proxy_frame_and_interpolated_position() {
    let (world, room_id) = test_world(Vec2::ZERO);
    let mut ecs = Ecs::default();
    let player = ecs
        .create_entity()
        .with(Player)
        .with(CurrentFrame {
            col: 2,
            row: 1,
            sprite_id: SpriteId(17),
            frame_size: vec2(8.0, 12.0),
            offset: vec2(1.0, -2.0),
            flip_x: true,
            ..Default::default()
        })
        .finish();
    let proxy = ecs
        .create_entity()
        .with(Transform {
            position: vec2(10.0, 20.0),
            ..Default::default()
        })
        .with(PlayerProxy)
        .with(Occluder {
            self_shadow: true,
            ..Occluder::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let mut sprite_manager = SpriteManager::default();
    sprite_manager
        .sprite_id_to_path
        .insert(SpriteId(17), PathBuf::from("animations/player.png"));
    let maps = collect_interpolated_room_layer_maps_with_registry(
        &ecs,
        &room_visibility_context(&world, room_id),
        &sprite_manager,
        0.5,
        Some(&std::collections::HashMap::from([(proxy, vec2(6.0, 16.0))])),
        None,
        &TileRegistry::default(),
    );
    let occluders = maps.occluders_for_layer(RoomLayer::Front);

    assert_eq!(occluders.len(), 1);
    assert_eq!(occluders[0].entity, proxy);
    assert!(occluders[0].self_shadow);
    assert_eq!(occluders[0].source, OccluderRenderSource::Alpha {
        sprite_id: SpriteId(17),
        source_rect: Rect::new(16.0, 12.0, 8.0, 12.0),
        destination: Rect::new(5.0, 4.0, 8.0, 12.0),
        flip_x: true,
    });
    assert_ne!(player, proxy);
}

#[test]
fn alpha_occluder_without_a_displayed_visual_is_not_collected() {
    let (world, room_id) = test_world(Vec2::ZERO);
    let mut ecs = Ecs::default();
    ecs.create_entity()
        .with(Transform::default())
        .with(Occluder::default())
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();
    ecs.create_entity()
        .with(Transform::default())
        .with(CurrentFrame {
            sprite_id: SpriteId(99),
            frame_size: vec2(16.0, 16.0),
            ..Default::default()
        })
        .with(Occluder::default())
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    assert!(collect_occluders(&ecs, &world, room_id).is_empty());
}

#[test]
fn geometry_occluder_uses_entity_pivot_and_world_offset() {
    let (world, room_id) = test_world(Vec2::ZERO);
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            position: vec2(50.0, 60.0),
            pivot: crate::ecs::Pivot::Center,
            ..Default::default()
        })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::Aabb {
                    width: 20.0,
                    height: 10.0,
                },
                offset: vec2(2.0, 3.0),
            },
            layer_scope: LightingLayerScope::AllVisibleLayers,
            occlusion: 0.35,
            self_shadow: true,
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let occluders = collect_occluders(&ecs, &world, room_id);

    assert_eq!(occluders.len(), 1);
    assert_eq!(occluders[0].entity, entity);
    assert_eq!(occluders[0].occlusion, 0.35);
    assert!(occluders[0].self_shadow);
    assert_eq!(occluders[0].source, OccluderRenderSource::Geometry {
        shape: crate::ecs::Shape2D::Aabb {
            width: 20.0,
            height: 10.0,
        },
        top_left: vec2(42.0, 58.0),
    });
}

#[test]
fn circle_and_capsule_occluders_preserve_their_world_geometry() {
    let (world, room_id) = test_world(Vec2::ZERO);
    let mut ecs = Ecs::default();
    let circle = ecs
        .create_entity()
        .with(Transform {
            position: vec2(20.0, 30.0),
            pivot: crate::ecs::Pivot::TopLeft,
            ..Default::default()
        })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::Circle { radius: 4.0 },
                offset: vec2(2.0, 3.0),
            },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();
    let capsule = ecs
        .create_entity()
        .with(Transform {
            position: vec2(40.0, 50.0),
            pivot: crate::ecs::Pivot::TopLeft,
            ..Default::default()
        })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::Capsule {
                    radius: 4.0,
                    height: 10.0,
                },
                offset: vec2(-1.0, 2.0),
            },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let occluders = collect_occluders(&ecs, &world, room_id);

    assert_eq!(occluders[0].entity, circle);
    assert_eq!(occluders[0].source, OccluderRenderSource::Geometry {
        shape: crate::ecs::Shape2D::Circle { radius: 4.0 },
        top_left: vec2(22.0, 33.0),
    });
    assert_eq!(occluders[1].entity, capsule);
    assert_eq!(occluders[1].source, OccluderRenderSource::Geometry {
        shape: crate::ecs::Shape2D::Capsule {
            radius: 4.0,
            height: 10.0,
        },
        top_left: vec2(39.0, 52.0),
    });
}

#[test]
fn tile_cell_occluders_cover_each_linked_placement_and_reject_invalid_sources() {
    let room_position = vec2(32.0, 48.0);
    let (world, room_id) = test_world(room_position);
    let mut registry = TileRegistry::default();
    let tile_cell_id = registry.insert(TileDef {
        sprite_id: SpriteId(1),
        components: vec![tile_definition_component_snapshot(Occluder {
            source: OccluderSource::TileCell,
            layer_scope: LightingLayerScope::OwningLayer,
            ..Occluder::default()
        })],
    });
    let cross_layer_id = registry.insert(TileDef {
        sprite_id: SpriteId(2),
        components: vec![tile_definition_component_snapshot(Occluder {
            source: OccluderSource::TileCell,
            layer_scope: LightingLayerScope::AllVisibleLayers,
            ..Occluder::default()
        })],
    });
    let invalid_geometry_id = registry.insert(TileDef {
        sprite_id: SpriteId(3),
        components: vec![tile_definition_component_snapshot(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::default(),
                offset: Vec2::ZERO,
            },
            layer_scope: LightingLayerScope::OwningLayer,
            ..Occluder::default()
        })],
    });
    let invalid_alpha_id = registry.insert(TileDef {
        sprite_id: SpriteId(4),
        components: vec![tile_definition_component_snapshot(Occluder::default())],
    });
    let no_occluder_id = registry.insert(TileDef {
        sprite_id: SpriteId(5),
        components: Vec::new(),
    });
    let mut ecs = Ecs::default();
    let first = ecs
        .create_entity()
        .with_current_room_layer(room_id, RoomLayer::Front)
        .with(TilePlacement::new(tile_cell_id, 3, 2))
        .with(Occluder {
            source: OccluderSource::TileCell,
            layer_scope: LightingLayerScope::OwningLayer,
            ..Occluder::default()
        })
        .finish();
    let second = ecs
        .create_entity()
        .with_current_room_layer(room_id, RoomLayer::Front)
        .with(TilePlacement::new(cross_layer_id, 5, 4))
        .with(Occluder {
            source: OccluderSource::TileCell,
            layer_scope: LightingLayerScope::AllVisibleLayers,
            ..Occluder::default()
        })
        .finish();
    let invalid_non_tile = ecs
        .create_entity()
        .with(Transform::default())
        .with(Occluder {
            source: OccluderSource::TileCell,
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();
    let invalid_tile = ecs
        .create_entity()
        .with_current_room_layer(room_id, RoomLayer::Front)
        .with(TilePlacement::new(invalid_geometry_id, 1, 1))
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::default(),
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .finish();
    let invalid_tile_alpha = ecs
        .create_entity()
        .with_current_room_layer(room_id, RoomLayer::Front)
        .with(TilePlacement::new(invalid_alpha_id, 6, 6))
        .with(Occluder {
            source: OccluderSource::DisplayedVisualAlpha,
            ..Default::default()
        })
        .finish();
    let tile_without_authored_occluder = ecs
        .create_entity()
        .with_current_room_layer(room_id, RoomLayer::Front)
        .with(TilePlacement::new(no_occluder_id, 7, 7))
        .with(Occluder {
            source: OccluderSource::TileCell,
            ..Default::default()
        })
        .finish();

    let occluders = collect_occluders_with_registry(&ecs, &world, room_id, &registry);

    assert_eq!(occluders.len(), 2);
    assert_eq!(occluders[0].entity, first);
    assert_eq!(occluders[0].source, OccluderRenderSource::TileCell {
        bounds: Rect::new(80.0, 80.0, 16.0, 16.0),
    });
    assert_eq!(occluders[1].entity, second);
    assert_eq!(occluders[1].source, OccluderRenderSource::TileCell {
        bounds: Rect::new(112.0, 112.0, 16.0, 16.0),
    });
    assert!(occluders.iter().all(|item| item.entity != invalid_non_tile));
    assert!(occluders.iter().all(|item| item.entity != invalid_tile));
    assert!(occluders.iter().all(|item| item.entity != invalid_tile_alpha));
    assert!(occluders
        .iter()
        .all(|item| item.entity != tile_without_authored_occluder));
}

#[test]
fn occluders_are_collected_in_entity_order() {
    let (world, room_id) = test_world(Vec2::ZERO);
    let mut ecs = Ecs::default();
    let later = ecs
        .create_entity()
        .with(Transform { z: 2, ..Default::default() })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::default(),
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();
    let earlier = ecs
        .create_entity()
        .with(Transform { z: 2, ..Default::default() })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: crate::ecs::Shape2D::default(),
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .with_current_room_layer(room_id, RoomLayer::Front)
        .finish();

    let occluders = collect_occluders(&ecs, &world, room_id);

    assert_eq!(occluders.iter().map(|item| item.entity).collect::<Vec<_>>(), vec![later, earlier]);
}

#[test]
fn alpha_threshold_blocks_only_at_or_above_half() {
    assert!(!alpha_blocks(0.499));
    assert!(alpha_blocks(0.5));
    assert!(alpha_blocks(1.0));
    assert!(!alpha_blocks(f32::NAN));
}

#[test]
fn occluder_render_source_reports_world_bounds_for_each_source_kind() {
    let expected_bounds = Rect::new(8.0, 12.0, 16.0, 24.0);
    let sources = [
        OccluderRenderSource::Alpha {
            sprite_id: SpriteId(1),
            source_rect: Rect::new(0.0, 0.0, 16.0, 24.0),
            destination: expected_bounds,
            flip_x: false,
        },
        OccluderRenderSource::Geometry {
            shape: crate::ecs::Shape2D::Aabb {
                width: expected_bounds.w,
                height: expected_bounds.h,
            },
            top_left: Vec2::new(expected_bounds.x, expected_bounds.y),
        },
        OccluderRenderSource::TileCell {
            bounds: expected_bounds,
        },
    ];

    assert!(sources.iter().all(|source| source.world_bounds() == Some(expected_bounds)));
}


#[test]
fn visibility_accumulator_initialization_writes_the_target_before_sampling() {
    let source = include_str!("../render_system_wgpu.rs");
    let initialization = source
        .split_once("ctx.clear_background(Color::new(0.0, 0.0, 0.0, 1.0));")
        .expect("visibility accumulator should be initialized explicitly")
        .1;
    let end_target = initialization
        .find("ctx.end_render_to_target();")
        .expect("visibility target should be ended after initialization");
    let initialization = &initialization[..end_target];

    assert!(initialization.contains("ctx.draw_rectangle("));
    assert!(initialization.contains("visibility_a.width() as f32"));
    assert!(initialization.contains("visibility_a.height() as f32"));

    let profile = include_str!("../../../../bishop/src/material/lighting_profile.rs");
    let profile_initialization = profile
        .split_once("context.begin_render_to_target(&initial_visibility);")
        .expect("lighting profile should initialize its visibility target")
        .1;
    let end_target = profile_initialization
        .find("context.end_render_to_target();")
        .expect("lighting profile visibility target should be ended after initialization");
    let profile_initialization = &profile_initialization[..end_target];

    assert!(profile_initialization.contains("context.draw_rectangle("));
    assert!(profile_initialization.contains("case.target_width as f32"));
    assert!(profile_initialization.contains("case.target_height as f32"));
}
