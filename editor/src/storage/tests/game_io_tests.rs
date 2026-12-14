use super::*;
use engine_core::ecs::{
    AudioSource, Cover, CoverMode, LightingLayerScope, Occluder, OccluderSource, SpriteId,
};
use engine_core::tiles::{TileGrid, TileRegion};
use engine_core::worlds::{
    BackRoomLayer, InteriorZone, InteriorZoneBounds, InteriorZoneId, InteriorZoneScope,
    LayerCompositionMode,
};

#[test]
fn create_new_game_creates_prefabs_folder() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("prefab_folder");

    let _game = create_new_game(test_game.name().to_string());

    assert!(prefabs_folder().is_dir());
    assert!(fonts_folder().is_dir());
}

#[test]
fn create_new_game_initializes_empty_asset_registry() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("asset_registry_default");
    set_game_name(test_game.name());

    let game = create_new_game(test_game.name().to_string());

    assert!(game.asset_registry.records().is_empty());
}

#[test]
fn shipped_demo_game_loads_with_slim_asset_registry_records() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());

    let loaded = load_game_by_name("Demo").expect("shipped Demo game should load");

    assert!(!loaded.asset_registry.records().is_empty());
}

#[test]
fn shipped_demo_world_singletons_have_audio_sources() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());

    let loaded = load_game_by_name("Demo").expect("shipped Demo game should load");

    for world in loaded.worlds() {
        assert!(
            loaded.ecs.has::<AudioSource>(world.singleton),
            "world '{}' singleton {:?} should have AudioSource",
            world.name,
            world.singleton
        );
    }
}

#[test]
fn load_game_by_name_rebuilds_room_entities_after_deserialize() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("room_entities_rebuild_on_load");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let room_id = game.worlds()[0].rooms()[0].id;
    let entity = game
        .ecs
        .create_entity()
        .with(Animation::default())
        .with_current_room(room_id)
        .finish();

    save_game(&game).unwrap();
    let loaded = load_game_by_name(test_game.name()).unwrap();

    assert!(
        loaded.ecs.entities_in_room(room_id).contains(&entity),
        "loaded game should rebuild room_entities for deserialized CurrentRoom components"
    );
}

#[test]
fn load_game_by_name_rebuilds_world_and_room_indexes_after_deserialize() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("world_room_index_rebuild_on_load");
    set_game_name(test_game.name());

    let game = create_new_game(test_game.name().to_string());
    let world_id = game.current_world().id;
    let room_id = game
        .current_world()
        .rooms()
        .first()
        .expect("new game should have one room")
        .id;

    save_game(&game).unwrap();
    let loaded = load_game_by_name(test_game.name()).unwrap();

    assert_eq!(
        loaded.get_world(world_id).map(|world| world.id),
        Some(world_id)
    );
    assert!(loaded.current_world().get_room(room_id).is_some());
}

#[test]
fn game_save_load_when_tile_registry_exists_then_loaded_registry_preserves_next_id() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("tile_registry_roundtrip");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let grid = TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 2,
        margin_y: 3,
        spacing_x: 1,
        spacing_y: 2,
    };
    let set_id = game
        .tile_registry
        .create_grid_set("Grassland".to_string(), SpriteId(3), grid, 21, 24)
        .expect("valid atlas grid should create a set");
    let set = game
        .tile_registry
        .get_set(set_id)
        .expect("created tile set should exist");
    let tile_ids = set.tile_ids.clone();
    let occluder = Occluder {
        source: OccluderSource::TileCell,
        layer_scope: LightingLayerScope::AllVisibleLayers,
        occlusion: 1.0,
        self_shadow: false,
    };
    let expected_occluder = tile_definition_component_snapshot(occluder);
    game.tile_registry.replace(
        tile_ids[2],
        TileDef {
            sprite_id: SpriteId(3),
            components: vec![expected_occluder.clone()],
        },
    );

    save_game(&game).expect("save should succeed");
    let mut loaded = load_game_by_name(test_game.name()).expect("load should succeed");

    let loaded_set = loaded
        .tile_registry
        .get_set(set_id)
        .expect("tile set should survive game round-trip");
    assert_eq!(loaded_set.name, "Grassland");
    assert_eq!(loaded_set.sprite_id, SpriteId(3));
    assert_eq!(loaded_set.grid, grid);
    assert_eq!(loaded_set.tile_ids, tile_ids);
    assert_eq!(loaded_set.region_for(tile_ids[0]), Some(TileRegion {
        x: 2,
        y: 3,
        width: 8,
        height: 8,
    }));
    assert_eq!(loaded_set.region_for(tile_ids[3]), Some(TileRegion {
        x: 11,
        y: 13,
        width: 8,
        height: 8,
    }));
    assert!(loaded
        .tile_registry
        .set_for_definition(tile_ids[2])
        .is_some_and(|set| set.id == set_id));
    assert!(loaded
        .tile_registry
        .get(tile_ids[2])
        .is_some_and(|definition| definition.components == vec![expected_occluder]));

    let next_set_id = loaded
        .tile_registry
        .create_grid_set("Next".to_string(), SpriteId(4), grid, 21, 24)
        .expect("next valid set should be created");
    assert!(next_set_id.0 > set_id.0);
    let next_tile_id = loaded
        .tile_registry
        .get_set(next_set_id)
        .and_then(|set| set.tile_ids.first())
        .copied()
        .expect("next set should have an entry");
    assert!(next_tile_id.0 > tile_ids.last().expect("tile set has entries").0);
}

#[test]
fn room_save_load_when_tile_placements_are_entities_then_tile_links_and_runtime_components_persist() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("tile_placement_roundtrip");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let room_id = game.current_world().rooms()[0].id;
    let tile_id = game.tile_registry.insert(TileDef {
        sprite_id: SpriteId(13),
        components: vec![tile_definition_component_snapshot(Solid(true))],
    });
    let entity = game
        .ecs
        .create_entity()
        .with(TilePlacement::new(tile_id, 4, 1))
        .with_current_room(room_id)
        .finish();

    save_game(&game).expect("save should succeed");
    let loaded = load_game_by_name(test_game.name()).expect("load should succeed");

    assert!(loaded.ecs.entities_in_room(room_id).contains(&entity));

    let loaded_tile = loaded
        .ecs
        .get::<TilePlacement>(entity)
        .expect("tile placement should load");
    assert_eq!(loaded_tile.definition, tile_id);
    assert_eq!((loaded_tile.grid_x, loaded_tile.grid_y), (4, 1));
    assert!(loaded.ecs.get::<Solid>(entity).is_some_and(|solid| solid.0));
}

#[test]
fn game_save_load_when_room_variant_has_back_layer_then_layers_round_trip() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("room_layers_roundtrip");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let room_id = game.current_world().rooms()[0].id;
    let room = game
        .current_world_mut()
        .expect("new game should have one world")
        .get_room_mut(room_id)
        .expect("new game should have one room");
    room.current_variant_mut().layers.back = Some(BackRoomLayer {
        composition_mode: LayerCompositionMode::DollsHouse,
        zone_scope: InteriorZoneScope::Occupied,
        interior_zones: vec![InteriorZone {
            id: InteriorZoneId(5),
            bounds: InteriorZoneBounds::new(16, 32, 48, 64),
        }],
    });

    save_game(&game).expect("save should succeed");
    let loaded = load_game_by_name(test_game.name()).expect("load should succeed");
    let loaded_room = loaded
        .current_world()
        .get_room(room_id)
        .expect("loaded game should keep its room data");

    let loaded_back = loaded_room.current_variant().layers.back.as_ref().unwrap();
    assert_eq!(loaded_back.composition_mode, LayerCompositionMode::DollsHouse);
    assert_eq!(loaded_back.zone_scope, InteriorZoneScope::Occupied);
    let loaded_zone = loaded_back.interior_zones[0];
    assert_eq!(loaded_zone.id, InteriorZoneId(5));
    assert_eq!(loaded_zone.bounds, InteriorZoneBounds::new(16, 32, 48, 64));
}

#[test]
fn cover_component_round_trips_through_tile_definition_sync() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("tile_definition_cover_roundtrip");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let room_id = game.current_world().rooms()[0].id;
    let tile_id = game.tile_registry.insert(TileDef {
        sprite_id: SpriteId(23),
        components: vec![tile_definition_component_snapshot(Cover::hide())],
    });
    let entity = game
        .ecs
        .create_entity()
        .with(TilePlacement::new(tile_id, 2, 3))
        .with_current_room(room_id)
        .finish();
    game.sync_tile_definition(tile_id);

    save_game(&game).expect("save should succeed");
    let loaded = load_game_by_name(test_game.name()).expect("load should succeed");

    let loaded_def = loaded
        .tile_registry
        .get(tile_id)
        .expect("tile definition should load");
    assert_eq!(loaded_def.components.len(), 1);
    assert_eq!(loaded_def.components[0].type_name, Cover::TYPE_NAME);
    assert_eq!(
        loaded.ecs.get::<Cover>(entity).map(|cover| cover.mode()),
        Some(CoverMode::Hide),
    );
}

#[test]
fn game_save_load_when_tile_registry_has_multiple_defs_then_all_defs_persist() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("tile_registry_multiple_defs");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let walkable_id = game.tile_registry.insert(TileDef {
        sprite_id: SpriteId(4),
        components: Vec::new(),
    });
    let solid_id = game.tile_registry.insert(TileDef {
        sprite_id: SpriteId(5),
        components: vec![tile_definition_component_snapshot(Solid(true))],
    });

    save_game(&game).expect("save should succeed");
    let loaded = load_game_by_name(test_game.name()).expect("load should succeed");

    assert!(loaded.tile_registry.get(walkable_id).is_some());
    assert!(loaded.tile_registry.get(solid_id).is_some());
}

#[test]
fn save_game_writes_split_layout() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("split_layout_save");
    set_game_name(test_game.name());

    let game = create_new_game(test_game.name().to_string());
    save_game(&game).unwrap();

    let resources = resources_folder(test_game.name());
    assert!(resources.join(paths::GAME_RON).is_file());
    assert!(resources.join(paths::ASSET_REGISTRY_RON).is_file());
    assert!(resources.join(paths::TILE_REGISTRY_RON).is_file());
    assert!(resources.join(paths::WORLDS_FOLDER).join("world-1.ron").is_file());
    assert!(resources.join(paths::PAYLOADS_FOLDER).join("room-1.ron").is_file());
}

#[test]
fn save_game_when_worlds_and_entries_exist_regenerates_world_navigation_lua_files() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("world_navigation_lua_save");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let mut extra_world = crate::world::world_creation::create_new_world(&mut game);
    extra_world.name = "Second World".to_string();
    let extra_world_id = extra_world.id;
    let extra_room_id = extra_world.rooms()[0].id;
    game.add_world(extra_world);

    game.ecs
        .create_entity()
        .with(WorldEntry {
            name: "Main Entry".to_string(),
            ..Default::default()
        })
        .with_current_room(extra_room_id)
        .finish();

    save_game(&game).unwrap();

    let engine_folder = scripts_folder().join(lua_dirs::ENGINE);
    let worlds =
        fs::read_to_string(engine_folder.join("data/worlds.lua")).expect("worlds.lua should exist");
    let entries = fs::read_to_string(engine_folder.join("data/entries.lua"))
        .expect("entries.lua should exist");

    assert!(
        worlds.contains("SecondWorld = { Id = 2, Name = \"Second World\" }"),
        "{worlds}"
    );
    assert!(entries.contains("SecondWorld = {"), "{entries}");
    assert!(
        entries.contains(&format!(
            "MainEntry = {{ WorldId = {}, RoomId = {}, Layer = \"Front\", EntryName = \"Main Entry\" }}",
            extra_world_id.0, extra_room_id.0
        )),
        "{entries}"
    );
}

#[test]
fn load_game_by_name_restores_room_entities_from_split_layout() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("split_layout_load");
    set_game_name(test_game.name());

    let mut game = create_new_game(test_game.name().to_string());
    let room_id = game.current_world().rooms()[0].id;
    let entity = game
        .ecs
        .create_entity()
        .with(Animation::default())
        .with_current_room(room_id)
        .finish();

    save_game(&game).unwrap();
    let loaded = load_game_by_name(&game.name).unwrap();

    assert!(loaded.ecs.entities_in_room(room_id).contains(&entity));
}
