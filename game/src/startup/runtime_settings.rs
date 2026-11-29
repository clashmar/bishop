use bishop::window::{DisplayMode, WindowConfig, WindowMode};
use engine_core::game::GameDataManifest;
use engine_core::logging::omni_error;
#[cfg(not(target_arch = "wasm32"))]
use engine_core::storage::editor_config::app_dir;
use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use uuid::Uuid;

pub(super) const RUNTIME_SETTINGS_FILE: &str = "settings.ron";

/// Shared runtime settings used by one game session.
pub type RuntimeSettingsHandle = Rc<RefCell<RuntimeSettings>>;

/// Shared display modes available to one game session.
pub type RuntimeDisplayModesHandle = Rc<RefCell<Vec<DisplayMode>>>;

/// Persistent player preferences for a single game.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct RuntimeSettings {
    /// Window-related preferences.
    pub window: WindowSettings,
    /// Audio-related preferences.
    pub audio: AudioSettings,
}

/// Display preferences for a game's runtime window.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct WindowSettings {
    /// The preferred window mode.
    pub mode: WindowMode,
    /// The preferred logical window width.
    pub width: u32,
    /// The preferred logical window height.
    pub height: u32,
}

/// Volume preferences for a game's audio output.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AudioSettings {
    /// The master audio volume in the range `0.0..=1.0`.
    pub master_volume: f32,
    /// The music audio volume in the range `0.0..=1.0`.
    pub music_volume: f32,
    /// The sound-effects audio volume in the range `0.0..=1.0`.
    pub sfx_volume: f32,
}

impl Default for WindowSettings {
    fn default() -> Self {
        let window_config = WindowConfig::new("Game")
            .with_mode(WindowMode::BorderlessFullscreen)
            .with_resizable(true);

        Self {
            mode: window_config.mode,
            width: window_config.width,
            height: window_config.height,
        }
    }
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master_volume: 1.0,
            music_volume: 1.0,
            sfx_volume: 1.0,
        }
    }
}

impl RuntimeSettings {
    fn validated(mut self) -> Self {
        if self.window.width == 0 || self.window.height == 0 {
            let defaults = WindowSettings::default();
            self.window.width = defaults.width;
            self.window.height = defaults.height;
        }
        self.audio.master_volume = clamp_runtime_volume(self.audio.master_volume);
        self.audio.music_volume = clamp_runtime_volume(self.audio.music_volume);
        self.audio.sfx_volume = clamp_runtime_volume(self.audio.sfx_volume);
        self
    }

    /// Builds the initial window configuration from the saved display preferences.
    pub fn window_config(&self, title: impl Into<String>) -> WindowConfig {
        WindowConfig::new(title)
            .with_mode(self.window.mode)
            .with_size(self.window.width, self.window.height)
    }
}

/// Loads per-game runtime settings, defaulting when they are unavailable.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_runtime_settings(game_id: Uuid) -> RuntimeSettings {
    load_runtime_settings_from_path(&runtime_settings_path(game_id))
}

/// Loads default runtime settings on WebAssembly targets.
#[cfg(target_arch = "wasm32")]
pub fn load_runtime_settings(_game_id: Uuid) -> RuntimeSettings {
    RuntimeSettings::default()
}

/// Loads settings for the game installed beside the current executable.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_runtime_settings_for_executable() -> RuntimeSettings {
    let Some(resources_dir) = engine_core::storage::resources_dir_from_exe() else {
        omni_error!("Could not resolve game resources before window creation; using defaults.");
        return RuntimeSettings::default();
    };
    let settings_dir = app_dir();
    let manifest_path = resources_dir.join(engine_core::constants::paths::GAME_RON);
    load_runtime_settings_for_manifest(&manifest_path, &settings_dir)
}

/// Loads default settings for WebAssembly, where resources are provided by the host.
#[cfg(target_arch = "wasm32")]
pub fn load_runtime_settings_for_executable() -> RuntimeSettings {
    RuntimeSettings::default()
}

/// Saves per-game runtime settings to the platform's application data directory.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_runtime_settings(game_id: Uuid, settings: &RuntimeSettings) -> io::Result<()> {
    save_runtime_settings_to_path(settings, &runtime_settings_path(game_id))
}

/// Reports that persistent runtime settings are unavailable on WebAssembly targets.
#[cfg(target_arch = "wasm32")]
pub fn save_runtime_settings(_game_id: Uuid, _settings: &RuntimeSettings) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Persistent runtime settings are unavailable on WebAssembly targets",
    ))
}

pub(crate) fn clamp_runtime_volume(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn runtime_settings_path(game_id: Uuid) -> PathBuf {
    runtime_settings_path_under(&app_dir(), game_id)
}

fn runtime_settings_path_under(settings_dir: &Path, game_id: Uuid) -> PathBuf {
    settings_dir
        .join(game_id.to_string())
        .join(RUNTIME_SETTINGS_FILE)
}

pub(super) fn load_runtime_settings_for_manifest(
    manifest_path: &Path,
    settings_dir: &Path,
) -> RuntimeSettings {
    let manifest_ron = match std::fs::read_to_string(manifest_path) {
        Ok(contents) => contents,
        Err(error) => {
            omni_error!(
                "Could not read game manifest '{}': {error}; using default runtime settings.",
                manifest_path.display()
            );
            return RuntimeSettings::default();
        }
    };
    let manifest = match ron::from_str::<GameDataManifest>(&manifest_ron) {
        Ok(manifest) => manifest,
        Err(error) => {
            omni_error!(
                "Could not parse game manifest '{}': {error}; using default runtime settings.",
                manifest_path.display()
            );
            return RuntimeSettings::default();
        }
    };

    load_runtime_settings_from_path(&runtime_settings_path_under(settings_dir, manifest.id))
}

pub(super) fn load_runtime_settings_from_path(path: &Path) -> RuntimeSettings {
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return RuntimeSettings::default();
        }
        Err(error) => {
            omni_error!(
                "Could not load runtime settings '{}': {error}",
                path.display()
            );
            return RuntimeSettings::default();
        }
    };

    match ron::from_str::<RuntimeSettings>(&contents) {
        Ok(settings) => settings.validated(),
        Err(error) => {
            omni_error!(
                "Could not parse runtime settings '{}': {error}",
                path.display()
            );
            RuntimeSettings::default()
        }
    }
}

pub(super) fn save_runtime_settings_to_path(
    settings: &RuntimeSettings,
    path: &Path,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let serialized = ron::ser::to_string_pretty(settings, PrettyConfig::default())
        .map_err(io::Error::other)?;
    std::fs::write(path, serialized)
}
