use super::ResourceSource;
use crate::audio::AudioManager;
use crate::audio::test_utils::TestBackend;
use crate::constants::paths;
use crate::ecs::{Solid, SpriteId};
use crate::game::Game;
use crate::hydration::{HydrationDriver, ResidencyKey, ScopeKey};
use crate::input::{InputActionId, InputActionMap, InputBinding, InputSource};
use crate::storage::resource_manifest::{ResourceEntry, ResourceKey, ResourceManifest};
use crate::storage::{
    hydrate_current_payloads_from_source, load_full_game_from_folder, load_game_shell_from_source,
    room_payload_path, save_game_to_folder, world_descriptor_path,
};
use crate::tiles::test_utils::two_column_grid_source;
use crate::tiles::{TileDef, TileGrid, tile_definition_component_snapshot};
use crate::worlds::{Room, RoomId, World, WorldId};
use bishop::KeyCode;
use mlua::Lua;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use tempfile::TempDir;
use uuid::Uuid;

fn key(path: &str) -> ResourceKey {
    ResourceKey::from_wire(path).unwrap()
}

fn one_file(path: &str, length: usize) -> ResourceManifest {
    ResourceManifest {
        files: vec![ResourceEntry { path: key(path), byte_len: length }],
    }
}

const FIXTURE_ACTION_ID: &str = "fixture_action";

fn fixture_action_map() -> InputActionMap {
    InputActionMap {
        actions: HashMap::from([(
            InputActionId::new(FIXTURE_ACTION_ID),
            vec![InputBinding {
                source: InputSource::Key(KeyCode::Space),
            }],
        )]),
    }
}

fn saved_one_room_game(root: &Path) -> (WorldId, RoomId, Uuid) {
    let mut game = Game::with_name("source_fixture");
    game.input_actions = fixture_action_map();
    let id = game.id;
    let (world_id, room_id) = (WorldId(1), RoomId(2));
    let mut world = World::new(world_id, "fixture".into(), 16.0);
    world.current_room_id = Some(room_id);
    world.add_room(Room::new(&mut game.ecs, room_id, 16.0));
    game.add_world(world);
    game.current_world_id = Some(world_id);
    game.asset_registry.register_asset_relative_path(SpriteId(3), "sprite.png").unwrap();
    save_game_to_folder(&game, root).unwrap();
    (world_id, room_id, id)
}

fn manifest_key(root: &Path, path: &Path) -> ResourceKey {
    ResourceKey::from_native(path.strip_prefix(root).unwrap()).unwrap()
}

fn split_bytes(
    root: &Path,
    world_id: WorldId,
    room_id: RoomId,
) -> (ResourceManifest, HashMap<ResourceKey, Vec<u8>>) {
    let mut files = HashMap::new();
    let paths = [
        root.join(paths::GAME_RON),
        root.join(paths::ECS_RON),
        root.join(paths::ASSET_REGISTRY_RON),
        root.join(paths::TILE_REGISTRY_RON),
        world_descriptor_path(root, world_id),
        room_payload_path(root, room_id),
    ];
    for path in paths {
        files.insert(manifest_key(root, &path), fs::read(path).unwrap());
    }
    let mut entries: Vec<_> = files.iter().map(|(path, bytes)| ResourceEntry {
        path: path.clone(), byte_len: bytes.len(),
    }).collect();
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    (ResourceManifest { files: entries }, files)
}

#[test]
fn tile_source_when_saved_and_loaded_from_resource_source_then_metadata_and_registry_ids_persist() {
    let Ok(root) = TempDir::new() else {
        panic!("test folder should be created");
    };
    let (world_id, room_id, _) = saved_one_room_game(root.path());
    let Ok(mut game) = load_full_game_from_folder(root.path()) else {
        panic!("saved game should load");
    };
    let grid = TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 0,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    };
    let Ok(set_id) = game
        .tile_registry
        .create_grid_set("Ground".to_string(), SpriteId(3), grid, 16, 16)
    else {
        panic!("valid grid set should be created");
    };
    let Some(tile_ids) = game
        .tile_registry
        .get_set(set_id)
        .map(|set| set.tile_ids.clone())
    else {
        panic!("created tile set should exist");
    };
    let source = match two_column_grid_source(grid, &tile_ids) {
        Ok(source) => source,
        Err(error) => panic!("test source path should be valid: {error}"),
    };
    let Ok(previous_source) = game.tile_registry.replace_set_source(set_id, Some(source.clone())) else {
        panic!("created tile set should accept source metadata");
    };
    assert!(previous_source.is_none());
    game.tile_registry.replace(
        tile_ids[1],
        TileDef {
            sprite_id: SpriteId(3),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        },
    );
    if let Err(error) = save_game_to_folder(&game, root.path()) {
        panic!("game with source metadata should save: {error}");
    }

    let (manifest, files) = split_bytes(root.path(), world_id, room_id);
    let Ok(bytes) = ResourceSource::from_prefetched(manifest, files) else {
        panic!("saved resources should form a valid source");
    };
    let Ok(mut loaded) = load_game_shell_from_source(&bytes) else {
        panic!("resource source should load a game shell");
    };
    if let Err(error) = hydrate_current_payloads_from_source(&bytes, &mut loaded) {
        panic!("resource source should hydrate the game: {error}");
    }
    let Some(loaded_set) = loaded.tile_registry.get_set(set_id) else {
        panic!("source-linked set should survive round-trip");
    };

    assert_eq!(loaded_set.source.as_ref(), Some(&source));
    assert_eq!(loaded_set.tile_ids, tile_ids);
    assert_eq!(loaded_set.region_for(tile_ids[3]), Some(crate::tiles::TileRegion {
        x: 8,
        y: 8,
        width: 8,
        height: 8,
    }));
    let Some(loaded_definition) = loaded.tile_registry.get(tile_ids[1]) else {
        panic!("tile definition should survive round-trip");
    };
    assert_eq!(
        loaded_definition.components,
        vec![tile_definition_component_snapshot(Solid(true))],
    );
    let Ok(next_set_id) = loaded
        .tile_registry
        .create_grid_set("Water".to_string(), SpriteId(3), grid, 8, 8)
    else {
        panic!("next tile set should be created after loading");
    };
    assert_eq!(next_set_id.0, set_id.0 + 1);
    let Some(next_set) = loaded.tile_registry.get_set(next_set_id) else {
        panic!("next tile set should exist");
    };
    assert!(next_set.tile_ids[0].0 > tile_ids[3].0);
}

#[test]
fn source_when_declared_resource_is_missing_reports_its_path() {
    let error = ResourceSource::from_prefetched(one_file(paths::GAME_RON, 3), HashMap::new())
        .err()
        .unwrap();

    assert!(error.to_string().contains(paths::GAME_RON));
}

#[test]
fn source_when_declared_resource_length_differs_rejects_it() {
    let mut files = HashMap::new();
    files.insert(key(paths::GAME_RON), vec![1]);

    let error = ResourceSource::from_prefetched(one_file(paths::GAME_RON, 3), files)
        .err()
        .unwrap();

    assert!(error.to_string().contains(paths::GAME_RON));
    assert!(error.to_string().contains("length"));
}

#[test]
fn source_when_undeclared_resource_is_fetched_rejects_it() {
    let mut files = HashMap::new();
    files.insert(key(paths::GAME_RON), vec![1]);
    files.insert(key(paths::ECS_RON), vec![2]);

    let error = ResourceSource::from_prefetched(one_file(paths::GAME_RON, 1), files)
        .err()
        .unwrap();

    assert!(error.to_string().contains(paths::ECS_RON));
}

#[test]
fn manifest_when_entries_are_unsorted_rejects_them() {
    let manifest = ResourceManifest {
        files: vec![
            ResourceEntry { path: key(paths::GAME_RON), byte_len: 1 },
            ResourceEntry { path: key(paths::ECS_RON), byte_len: 1 },
        ],
    };

    assert!(manifest.validate().unwrap_err().to_string().contains("sorted"));
}

#[test]
fn manifest_when_entries_are_duplicated_rejects_them() {
    let manifest = ResourceManifest {
        files: vec![
            ResourceEntry { path: key(paths::GAME_RON), byte_len: 1 },
            ResourceEntry { path: key(paths::GAME_RON), byte_len: 1 },
        ],
    };

    assert!(manifest.validate().unwrap_err().to_string().contains("duplicate"));
}

#[test]
fn manifest_when_path_escapes_or_is_noncanonical_rejects_it() {
    for path in ["../game.ron", "/game.ron", "./game.ron", "worlds//game.ron", "worlds\\game.ron"] {
        let error = ResourceKey::from_wire(path).unwrap_err();
        assert!(error.to_string().contains(path), "{error}");
    }
}

#[test]
fn prefetched_files_under_when_nested_lists_only_matching_directory_in_order() {
    let dir = Path::new(paths::PREFABS_FOLDER);
    let paths = [dir.join("z.prefab"), dir.join("nested/a.prefab"),
        Path::new(paths::SCRIPTS_FOLDER).join("ignored.lua")];
    let mut files = HashMap::new();
    let mut manifest = Vec::new();
    for path in paths {
        let key = ResourceKey::from_native(&path).unwrap();
        files.insert(key.clone(), vec![1]);
        manifest.push(ResourceEntry { path: key, byte_len: 1 });
    }
    manifest.sort_by(|left, right| left.path.cmp(&right.path));
    let source = ResourceSource::from_prefetched(ResourceManifest { files: manifest }, files).unwrap();

    let found = source.prefetched_files_under(dir).unwrap();

    assert_eq!(found, vec![ResourceKey::from_native(&dir.join("nested/a.prefab")).unwrap(),
        ResourceKey::from_native(&dir.join("z.prefab")).unwrap()]);
}

#[test]
fn lua_sources_when_prefetched_file_is_invalid_utf8_reports_its_path() {
    let path = Path::new(paths::SCRIPTS_FOLDER).join("bad.lua");
    let key = ResourceKey::from_native(&path).unwrap();
    let mut files = HashMap::new();
    files.insert(key.clone(), vec![255]);
    let source = ResourceSource::from_prefetched(one_file(key.as_str(), 1), files).unwrap();

    let error = source.prefetched_lua_sources().unwrap_err();

    assert!(error.to_string().contains(key.as_str()), "{error}");
}

#[test]
fn source_when_prefetched_reads_declared_bytes_and_reports_missing_lookup() {
    let mut files = HashMap::new();
    files.insert(key(paths::GAME_RON), vec![1, 2, 3]);
    let source = ResourceSource::from_prefetched(one_file(paths::GAME_RON, 3), files).unwrap();

    assert_eq!(source.read_required(Path::new(paths::GAME_RON)).unwrap(), vec![1, 2, 3]);
    assert!(source.read_optional(Path::new(paths::ECS_RON)).unwrap().is_none());
    assert!(source.read_required(Path::new(paths::ECS_RON)).unwrap_err().to_string().contains(paths::ECS_RON));
}

#[test]
fn split_layout_when_loaded_from_bytes_matches_folder_shell_and_payload() {
    let root = TempDir::new().unwrap();
    let (world_id, room_id, _) = saved_one_room_game(root.path());
    let (manifest, files) = split_bytes(root.path(), world_id, room_id);
    let bytes = ResourceSource::from_prefetched(manifest, files).unwrap();
    let folder = ResourceSource::Folder(root.path().to_path_buf());

    let mut disk_game = load_game_shell_from_source(&folder).unwrap();
    let mut byte_game = load_game_shell_from_source(&bytes).unwrap();
    hydrate_current_payloads_from_source(&folder, &mut disk_game).unwrap();
    hydrate_current_payloads_from_source(&bytes, &mut byte_game).unwrap();

    assert_eq!(disk_game.name, byte_game.name);
    assert_eq!(disk_game.current_world().current_room_id, byte_game.current_world().current_room_id);
    assert_eq!(disk_game.current_world().current_room().unwrap().variants.len(),
        byte_game.current_world().current_room().unwrap().variants.len());
    assert_eq!(ron::to_string(&disk_game.ecs).unwrap(), ron::to_string(&byte_game.ecs).unwrap());
    assert_eq!(ron::to_string(&disk_game.asset_registry).unwrap(),
        ron::to_string(&byte_game.asset_registry).unwrap());
    assert_eq!(ron::to_string(&disk_game.tile_registry).unwrap(),
        ron::to_string(&byte_game.tile_registry).unwrap());
}

#[test]
fn split_layout_when_reloaded_from_folder_and_prefetched_bytes_preserves_game_id() {
    let root = TempDir::new().unwrap();
    let (world_id, room_id, authored_id) = saved_one_room_game(root.path());
    let (manifest, files) = split_bytes(root.path(), world_id, room_id);
    let bytes = ResourceSource::from_prefetched(manifest, files).unwrap();

    let from_disk = load_full_game_from_folder(root.path()).unwrap();
    let from_bytes = load_game_shell_from_source(&bytes).unwrap();

    assert_eq!(from_disk.id, authored_id);
    assert_eq!(from_bytes.id, authored_id);
    assert_eq!(from_disk.input_actions, fixture_action_map());
    assert_eq!(from_bytes.input_actions, fixture_action_map());
}

#[test]
fn split_layout_when_descriptor_is_missing_reports_its_path() {
    let root = TempDir::new().unwrap();
    let (world_id, room_id, _) = saved_one_room_game(root.path());
    let (mut manifest, mut files) = split_bytes(root.path(), world_id, room_id);
    let missing = world_descriptor_path(root.path(), world_id);
    let key = manifest_key(root.path(), &missing);
    manifest.files.retain(|entry| entry.path != key);
    files.remove(&key);
    let bytes = ResourceSource::from_prefetched(manifest, files).unwrap();

    let error = load_game_shell_from_source(&bytes).err().unwrap();
    assert!(error.to_string().contains(key.as_str()), "{error}");
}

#[test]
fn deferred_room_hydration_uses_retained_bytes_without_the_source_folder() {
    let root = TempDir::new().unwrap();
    let (world_id, room_id, _) = saved_one_room_game(root.path());
    let (manifest, files) = split_bytes(root.path(), world_id, room_id);
    let bytes = ResourceSource::from_prefetched(manifest, files).unwrap();
    let mut game = load_game_shell_from_source(&bytes).unwrap();
    assert!(game.current_world().current_room().unwrap().variants.is_empty());
    drop(root);

    let mut audio_manager = AudioManager::new::<TestBackend>();
    let mut driver = HydrationDriver { game: &mut game, audio_manager: &mut audio_manager };
    driver.hydrate_key_runtime(ResidencyKey::Scope(ScopeKey::Room(room_id)), &Lua::new()).unwrap();

    assert!(!driver.game.current_world().current_room().unwrap().variants.is_empty());
}

#[test]
fn current_payload_when_ron_is_malformed_reports_its_path() {
    let root = TempDir::new().unwrap();
    let (world_id, room_id, _) = saved_one_room_game(root.path());
    let (mut manifest, mut files) = split_bytes(root.path(), world_id, room_id);
    let payload = room_payload_path(root.path(), room_id);
    let key = manifest_key(root.path(), &payload);
    let broken = b"not valid RON".to_vec();
    files.insert(key.clone(), broken.clone());
    manifest.files.iter_mut().find(|entry| entry.path == key).unwrap().byte_len = broken.len();
    let bytes = ResourceSource::from_prefetched(manifest, files).unwrap();
    let mut game = load_game_shell_from_source(&bytes).unwrap();

    let error = hydrate_current_payloads_from_source(&bytes, &mut game).unwrap_err();
    assert!(error.to_string().contains(key.as_str()), "{error}");
}
