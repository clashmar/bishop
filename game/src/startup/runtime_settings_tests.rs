use super::runtime_settings::{
    load_runtime_settings_for_manifest, load_runtime_settings_from_path,
    save_runtime_settings_to_path, AudioSettings, RuntimeSettings, WindowSettings,
    RUNTIME_SETTINGS_FILE,
};
use bishop::window::{WindowConfig, WindowMode};
use engine_core::constants::paths;
use engine_core::game::GameDataManifest;
use engine_core::input::InputActionMap;
use std::fmt::Debug;
use std::fs;
use tempfile::tempdir;
use uuid::Uuid;

fn assert_success<T, E: Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("expected success, got error: {error:?}"),
    }
}

#[test]
fn runtime_settings_defaults_match_game_window_and_audio_defaults() {
    let startup_window = WindowConfig::new("Game")
        .with_mode(WindowMode::BorderlessFullscreen)
        .with_resizable(true);
    let settings = RuntimeSettings::default();

    assert_eq!(settings.window.mode, startup_window.mode);
    assert_eq!(settings.window.width, startup_window.width);
    assert_eq!(settings.window.height, startup_window.height);
    assert_eq!(settings.audio.master_volume, 1.0);
    assert_eq!(settings.audio.music_volume, 1.0);
    assert_eq!(settings.audio.sfx_volume, 1.0);
}

#[test]
fn runtime_settings_ron_round_trip_preserves_values() {
    let settings = RuntimeSettings {
        window: WindowSettings {
            mode: WindowMode::Windowed,
            width: 1280,
            height: 720,
        },
        audio: AudioSettings {
            master_volume: 0.8,
            music_volume: 0.6,
            sfx_volume: 0.4,
        },
    };

    let serialized = assert_success(ron::to_string(&settings));
    let deserialized: RuntimeSettings = assert_success(ron::from_str(&serialized));

    assert_eq!(deserialized, settings);
}

#[test]
fn missing_runtime_settings_file_uses_defaults() {
    let directory = assert_success(tempdir());
    let path = directory.path().join("missing.ron");

    assert_eq!(
        load_runtime_settings_from_path(&path),
        RuntimeSettings::default()
    );
}

#[test]
fn malformed_runtime_settings_file_uses_defaults() {
    let directory = assert_success(tempdir());
    let path = directory.path().join(RUNTIME_SETTINGS_FILE);
    assert_success(fs::write(&path, "not valid RON"));

    assert_eq!(
        load_runtime_settings_from_path(&path),
        RuntimeSettings::default()
    );
}

#[test]
fn loading_runtime_settings_clamps_volume_values() {
    let directory = assert_success(tempdir());
    let path = directory.path().join(RUNTIME_SETTINGS_FILE);
    let mut settings = RuntimeSettings::default();
    settings.audio.master_volume = 1.5;
    settings.audio.music_volume = -0.5;
    settings.audio.sfx_volume = 0.35;
    let serialized = assert_success(ron::to_string(&settings));
    assert_success(fs::write(&path, serialized));

    let loaded = load_runtime_settings_from_path(&path);

    assert_eq!(loaded.audio.master_volume, 1.0);
    assert_eq!(loaded.audio.music_volume, 0.0);
    assert_eq!(loaded.audio.sfx_volume, 0.35);
}

#[test]
fn invalid_runtime_window_dimensions_fall_back_to_defaults() {
    let directory = assert_success(tempdir());
    let path = directory.path().join(RUNTIME_SETTINGS_FILE);
    let mut settings = RuntimeSettings::default();
    settings.window.width = 0;
    settings.window.height = 720;
    let serialized = assert_success(ron::to_string(&settings));
    assert_success(fs::write(&path, serialized));

    let loaded = load_runtime_settings_from_path(&path);
    let defaults = RuntimeSettings::default();

    assert_eq!(loaded.window.width, defaults.window.width);
    assert_eq!(loaded.window.height, defaults.window.height);
}

#[test]
fn invalid_runtime_window_mode_falls_back_to_defaults() {
    let directory = assert_success(tempdir());
    let path = directory.path().join(RUNTIME_SETTINGS_FILE);
    let settings = RuntimeSettings::default();
    let serialized = assert_success(ron::to_string(&settings));
    let invalid_mode = serialized.replace("BorderlessFullscreen", "UnsupportedMode");
    assert_ne!(invalid_mode, serialized);
    assert_success(fs::write(&path, invalid_mode));

    assert_eq!(
        load_runtime_settings_from_path(&path),
        RuntimeSettings::default()
    );
}

#[test]
fn save_and_load_runtime_settings_use_the_injected_path() {
    let directory = assert_success(tempdir());
    let path = directory.path().join("per-game").join(RUNTIME_SETTINGS_FILE);
    let settings = RuntimeSettings {
        window: WindowSettings {
            mode: WindowMode::ExclusiveFullscreen,
            width: 1920,
            height: 1080,
        },
        audio: AudioSettings {
            master_volume: 0.9,
            music_volume: 0.7,
            sfx_volume: 0.3,
        },
    };

    assert_success(save_runtime_settings_to_path(&settings, &path));

    assert_eq!(load_runtime_settings_from_path(&path), settings);
}

#[test]
fn manifest_uuid_selects_the_game_specific_runtime_settings_file() {
    let resources_dir = assert_success(tempdir());
    let settings_dir = assert_success(tempdir());
    let game_id = Uuid::new_v4();
    let manifest = GameDataManifest {
        version: 1,
        id: game_id,
        name: "SettingsTest".to_string(),
        current_world_id: None,
        start_world_id: None,
        world_ids: Vec::new(),
        input_actions: InputActionMap::default(),
    };
    let manifest_path = resources_dir.path().join(paths::GAME_RON);
    let manifest_ron = assert_success(ron::to_string(&manifest));
    assert_success(fs::write(&manifest_path, manifest_ron));

    let mut settings = RuntimeSettings::default();
    settings.window.mode = WindowMode::Windowed;
    settings.window.width = 1366;
    settings.window.height = 768;
    let settings_path = settings_dir
        .path()
        .join(game_id.to_string())
        .join(RUNTIME_SETTINGS_FILE);
    assert_success(save_runtime_settings_to_path(&settings, &settings_path));

    assert_eq!(
        load_runtime_settings_for_manifest(&manifest_path, settings_dir.path()),
        settings
    );
}

#[test]
fn runtime_settings_map_to_window_mode_and_dimensions() {
    let mut settings = RuntimeSettings::default();
    settings.window.mode = WindowMode::Windowed;
    settings.window.width = 1280;
    settings.window.height = 720;

    let config = settings.window_config("SettingsTest");

    assert_eq!(config.title, "SettingsTest");
    assert_eq!(config.mode, WindowMode::Windowed);
    assert_eq!(config.width, 1280);
    assert_eq!(config.height, 720);
}
