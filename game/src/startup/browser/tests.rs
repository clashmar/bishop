use super::asset::browser_entry_mode;
use crate::engine::EngineEntryMode;
use crate::save_system::{
    FileSaveStore, RuntimeSaveDocument, RuntimeSaveMetadata, SaveLane, SaveSlotKey, SaveStore,
    SaveStoreHandle, SaveWrite, RUNTIME_SAVE_SCHEMA_VERSION,
};
use crate::scripting::script_system::ScriptSystem;
use crate::startup::StartupAsset;
use crate::startup::{prepare_browser_game, prepare_browser_game_direct, RuntimeSettings};
use bishop::prelude::{Texture2D, TextureLoader, Vec2};
use engine_core::constants::paths;
use engine_core::ecs::{Active, CurrentRoom, Player, PlayerProxy, Script, ScriptId, Transform, WorldEntry};
use engine_core::game::Game;
use engine_core::prefab::{PrefabAsset, PrefabId, PrefabNode};
use engine_core::scripting::{EventBus, install_prefetched};
use engine_core::scripting::lua_constants::{lua_dirs, lua_files};
use engine_core::storage::{
    ResourceEntry, ResourceKey, ResourceManifest, ResourceSource, load_game_shell_from_source,
    room_payload_path, save_game_to_folder, world_descriptor_path,
};
use engine_core::worlds::{Room, RoomId, RoomLayer, World, WorldId};
use mlua::Lua;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use uuid::Uuid;

struct StaticDocumentStore {
    document: RuntimeSaveDocument,
}

impl SaveStore for StaticDocumentStore {
    fn submit(&mut self, _document: RuntimeSaveDocument) -> io::Result<SaveWrite> {
        Ok(SaveWrite::Committed)
    }

    fn take_completed(&mut self) -> Vec<(u64, io::Result<()>)> {
        Vec::new()
    }

    fn latest(&self) -> io::Result<Option<RuntimeSaveDocument>> {
        Ok(Some(self.document.clone()))
    }
}

fn test_save_store() -> SaveStoreHandle {
    Rc::new(RefCell::new(FileSaveStore))
}

fn prefetched_scripts(entries: &[(&Path, &[u8])]) -> ResourceSource {
    let mut files = HashMap::new();
    let mut manifest = Vec::new();
    for (path, bytes) in entries {
        let key = ResourceKey::from_native(path).unwrap();
        files.insert(key.clone(), bytes.to_vec());
        manifest.push(ResourceEntry { path: key, byte_len: bytes.len() });
    }
    manifest.sort_by(|left, right| left.path.cmp(&right.path));
    ResourceSource::from_prefetched(ResourceManifest { files: manifest }, files).unwrap()
}

#[test]
fn browser_startup_when_title_is_authored_uses_trimmed_menu_id() {
    let startup = StartupAsset {
        title_menu_id: " authored_title ".into(),
        ..Default::default()
    };
    let contents = ron::to_string(&startup).unwrap();
    let source = prefetched_scripts(&[(Path::new(paths::STARTUP_RON), contents.as_bytes())]);

    let entry_mode = browser_entry_mode(&source).unwrap();

    assert_eq!(entry_mode, EngineEntryMode::StartMenu { menu_id: "authored_title".into() });
}

#[test]
fn browser_startup_when_missing_enters_gameplay() {
    let source = prefetched_scripts(&[]);

    assert_eq!(browser_entry_mode(&source).unwrap(), EngineEntryMode::Playing);
}

#[test]
fn browser_startup_when_malformed_reports_resource_path() {
    let source = prefetched_scripts(&[(Path::new(paths::STARTUP_RON), b"(title_menu_id: [")]);

    let error = browser_entry_mode(&source).unwrap_err();

    assert!(error.contains(paths::STARTUP_RON), "{error}");
}

#[test]
fn browser_script_when_main_is_missing_reports_path_without_silent_success() {
    let lua = Lua::new();
    let source = prefetched_scripts(&[]);
    install_prefetched(&lua, source.prefetched_lua_sources().unwrap()).unwrap();
    let main = Path::new(paths::SCRIPTS_FOLDER).join(lua_files::MAIN);

    let error = ScriptSystem::init_from_source(
        &lua,
        &EventBus::default(),
        &source,
        Rc::new(RefCell::new(RuntimeSettings::default())),
        Rc::new(RefCell::new(Vec::new())),
        Uuid::nil(),
    )
    .unwrap_err();

    assert!(error.to_string().contains(ResourceKey::from_native(&main).unwrap().as_str()), "{error}");
}

#[test]
fn browser_script_when_prefetched_runs_globals_main_and_theme_module() {
    let main = Path::new(paths::SCRIPTS_FOLDER).join(lua_files::MAIN);
    let globals = Path::new(paths::SCRIPTS_FOLDER).join(lua_dirs::ENGINE).join(lua_files::GLOBALS);
    let helper = Path::new(paths::THEMES_FOLDER).join("helper.lua");
    let source = prefetched_scripts(&[
        (&main, b"browser_loaded = browser_globals .. require('helper').kind"),
        (&globals, b"browser_globals = 'prefetched-'"),
        (&helper, b"return { kind = 'theme' }"),
    ]);
    let lua = Lua::new();
    install_prefetched(&lua, source.prefetched_lua_sources().unwrap()).unwrap();

    ScriptSystem::init_from_source(
        &lua,
        &EventBus::default(),
        &source,
        Rc::new(RefCell::new(RuntimeSettings::default())),
        Rc::new(RefCell::new(Vec::new())),
        Uuid::nil(),
    )
    .unwrap();

    assert_eq!(lua.globals().get::<String>("browser_loaded").unwrap(), "prefetched-theme");
}

struct FailingTextureLoader;

impl TextureLoader for FailingTextureLoader {
    fn load_texture_from_bytes(&self, _data: &[u8]) -> Result<Texture2D, String> {
        Err("synthetic GPU unavailable".into())
    }

    fn load_texture_from_path(&self, _path: &str) -> Result<Texture2D, String> {
        Err("synthetic filesystem unavailable".into())
    }

    fn empty_texture(&self) -> Texture2D {
        panic!("synthetic no-PNG startup must not allocate a GPU texture")
    }
}

fn synthetic_game_source(
    main: Option<&[u8]>,
    entity_script: Option<&[u8]>,
    prefab: Option<Option<&[u8]>>,
    startup: Option<&[u8]>,
) -> (Game, ResourceSource) {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let mut authored = Game::with_name("browser_fixture");
    let (world_id, room_id) = (WorldId(7), RoomId(9));
    let mut world = World::new(world_id, "synthetic".into(), 16.0);
    world.current_room_id = Some(room_id);
    world.add_room(Room::new(&mut authored.ecs, room_id, 16.0));
    authored.add_world(world);
    authored.current_world_id = Some(world_id);
    if prefab.is_some() {
        authored.asset_registry.register_asset_relative_path(PrefabId(1), "Fixture.prefab").unwrap();
    }
    if entity_script.is_some() {
        authored.asset_registry.register_asset_relative_path(ScriptId(3), "entity.lua").unwrap();
        authored.ecs.create_entity().with(Script {
            script_id: ScriptId(3), ..Default::default()
        }).with_current_room(room_id).finish();
    }
    save_game_to_folder(&authored, root).unwrap();

    let paths = [
        root.join(paths::GAME_RON), root.join(paths::ECS_RON),
        root.join(paths::ASSET_REGISTRY_RON), root.join(paths::TILE_REGISTRY_RON),
        world_descriptor_path(root, world_id), room_payload_path(root, room_id),
    ];
    let mut files: Vec<(PathBuf, Vec<u8>)> = paths.into_iter().map(|path| {
        let bytes = fs::read(&path).unwrap();
        (path.strip_prefix(root).unwrap().to_path_buf(), bytes)
    }).collect();
    if let Some(bytes) = main {
        files.push((Path::new(paths::SCRIPTS_FOLDER).join(lua_files::MAIN), bytes.to_vec()));
    }
    if let Some(bytes) = startup {
        files.push((Path::new(paths::STARTUP_RON).to_path_buf(), bytes.to_vec()));
    }
    if let Some(bytes) = entity_script {
        files.push((Path::new(paths::SCRIPTS_FOLDER).join("entity.lua"), bytes.to_vec()));
    }
    if let Some(Some(bytes)) = prefab {
        files.push((Path::new(paths::PREFABS_FOLDER).join("Fixture.prefab"), bytes.to_vec()));
    }
    let manifest = ResourceManifest { files: files.iter().map(|(path, bytes)| ResourceEntry {
        path: ResourceKey::from_native(path).unwrap(),
        byte_len: bytes.len(),
    }).collect() };
    let mut manifest = manifest;
    manifest.files.sort_by(|left, right| left.path.cmp(&right.path));
    let contents = files.into_iter().map(|(path, bytes)| {
        (ResourceKey::from_native(&path).unwrap(), bytes)
    }).collect();
    let source = ResourceSource::from_prefetched(manifest, contents).unwrap();
    (load_game_shell_from_source(&source).unwrap(), source)
}

#[test]
fn browser_game_when_main_is_missing_reports_startup_failure() {
    let (game, source) = synthetic_game_source(None, None, None, None);
    let error = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).err().unwrap();
    let main = Path::new(paths::SCRIPTS_FOLDER).join(lua_files::MAIN);
    assert!(error.contains(ResourceKey::from_native(&main).unwrap().as_str()), "{error}");
}

#[test]
fn browser_game_when_startup_is_malformed_reports_its_path() {
    let (game, source) = synthetic_game_source(
        Some(b"browser_boot = 'main'"), None, None, Some(b"(title_menu_id: ["),
    );

    let error = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).err().unwrap();

    assert!(error.contains(paths::STARTUP_RON), "{error}");
}

#[test]
fn browser_checkpoint_when_startup_is_malformed_keeps_direct_room_preparation() {
    let (game, source) = synthetic_game_source(
        Some(b"browser_boot = 'main'"), None, None, Some(b"(title_menu_id: ["),
    );

    let prepared = prepare_browser_game_direct(game, source, &FailingTextureLoader, test_save_store()).unwrap();

    assert_eq!(prepared.prepared.game.current_world().current_room_id, Some(RoomId(9)));
}

#[test]
fn browser_game_when_authored_scripts_are_present_prepares_real_instance() {
    let (game, source) = synthetic_game_source(
        Some(b"browser_boot = 'main'"),
        Some(b"return { init = function(self) end, update = function(self, dt) end }"),
        None,
        None,
    );
    let prepared = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).unwrap();

    assert_eq!(prepared.builder.lua.globals().get::<String>("browser_boot").unwrap(), "main");
    assert_eq!(prepared.prepared.game.script_manager.instance_count(), 1);
    assert_eq!(prepared.prepared.game.current_world().current_room_id, Some(RoomId(9)));
    assert_eq!(prepared.prepared.game.text_manager.get_text_root(), Path::new(paths::TEXT_FOLDER));
}

fn fixture_prefab_bytes() -> Vec<u8> {
    ron::to_string(&PrefabAsset {
        id: PrefabId(1),
        name: "Fixture".into(),
        next_node_id: 2,
        root_node_id: 1,
        nodes: vec![PrefabNode {
            node_id: 1, parent_node_id: None, components: Vec::new(),
        }],
    }).unwrap().into_bytes()
}

#[test]
fn browser_game_when_prefab_is_prefetched_loads_the_runtime_definition() {
    let bytes = fixture_prefab_bytes();
    let (game, source) = synthetic_game_source(Some(b"browser_boot = 'main'"), None, Some(Some(&bytes)), None);

    let prepared = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).unwrap();

    assert!(prepared.prepared.game.prefab_manager.prefab_named("Fixture").is_some());
}

#[test]
fn browser_start_when_player_is_unroomed_places_them_at_authored_start_entry() {
    let (mut game, source) = synthetic_game_source(Some(b"browser_boot = 'main'"), None, None, None);
    let expected = Vec2::new(18.0, 25.0);
    game.ecs.create_entity().with(WorldEntry {
        name: WorldEntry::START_NAME.to_string(), is_start: true,
    }).with(Transform { position: expected, ..Default::default() })
        .with_current_room_layer(RoomId(9), RoomLayer::Back).finish();
    let player = game.ecs.create_entity().with(Player).with(Active::default())
        .with(Transform::default()).finish();
    let prepared = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).unwrap();

    assert_eq!(prepared.prepared.game.ecs.get::<CurrentRoom>(player).copied(),
        Some(CurrentRoom::new(RoomId(9), RoomLayer::Back)));
    assert_eq!(prepared.prepared.game.ecs.get::<Transform>(player).unwrap().position, expected);
}

#[test]
fn browser_start_when_proxy_is_in_start_room_uses_proxy_position_without_rendering_proxy() {
    let (mut game, source) = synthetic_game_source(Some(b"browser_boot = 'main'"), None, None, None);
    game.ecs.create_entity().with(WorldEntry {
        name: WorldEntry::START_NAME.to_string(), is_start: true,
    }).with(Transform { position: Vec2::new(18.0, 25.0), ..Default::default() })
        .with_current_room_layer(RoomId(9), RoomLayer::Back).finish();
    let proxy_position = Vec2::new(41.0, 59.0);
    game.ecs.create_entity().with(PlayerProxy)
        .with(Transform { position: proxy_position, ..Default::default() })
        .with_current_room(RoomId(9)).finish();
    let player = game.ecs.create_entity().with(Player).with(Active::default())
        .with(Transform::default()).finish();

    let prepared = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).unwrap();

    assert_eq!(prepared.prepared.game.ecs.get::<CurrentRoom>(player).copied(),
        Some(CurrentRoom::new(RoomId(9), RoomLayer::Back)));
    assert_eq!(prepared.prepared.game.ecs.get::<Transform>(player).unwrap().position, proxy_position);
    assert!(prepared.prepared.game.ecs.get_store::<PlayerProxy>().data.is_empty());
}

#[test]
fn browser_game_when_registered_prefab_is_missing_reports_its_path() {
    let (game, source) = synthetic_game_source(Some(b"browser_boot = 'main'"), None, Some(None), None);

    let error = prepare_browser_game(game, source, &FailingTextureLoader, test_save_store()).err().unwrap();

    let expected = Path::new(paths::PREFABS_FOLDER).join("Fixture.prefab");
    assert!(error.contains(ResourceKey::from_native(&expected).unwrap().as_str()), "{error}");
}

#[test]
fn browser_restore_when_latest_belongs_to_another_game_rejects_before_preparing() {
    let (game, source) = synthetic_game_source(Some(b"engine.update = function() end"), None, None, None);
    let document = RuntimeSaveDocument {
        metadata: RuntimeSaveMetadata {
            schema_version: RUNTIME_SAVE_SCHEMA_VERSION,
            game_id: Uuid::new_v4(),
            game_name: game.name.clone(),
            lane: SaveLane::Autosave,
            slot: SaveSlotKey::Default,
            saved_at_unix_ms: 0,
        },
        sections: HashMap::new(),
    };
    let store: SaveStoreHandle = Rc::new(RefCell::new(StaticDocumentStore { document }));

    let error = super::restore::prepare_browser_game_restore(game, source, &FailingTextureLoader, store)
        .err().unwrap();

    assert!(error.contains("save belongs to another game"), "{error}");
}
