mod asset;
mod bootstrap;
mod browser;
mod playtest_args;
mod rebootstrap;
mod runtime_icon;
mod runtime_settings;
#[cfg(test)]
mod runtime_settings_tests;
mod save_restore;
#[cfg(test)]
mod tests;

pub use asset::{
    load_startup_for_game_name, load_startup_from_resources, LoadingConfig,
    StartupAsset, StartupScreenContent, StartupScreenSpec,
};
pub use bootstrap::{StartupController, StartupSource};
pub use browser::{
    PreparedBrowserGame, assemble_browser_game, prepare_browser_game, prepare_browser_game_direct,
    restart_browser_game, restore_browser_game,
};
pub use playtest_args::PlaytestLaunchArgs;
pub use rebootstrap::{entry_mode_for_intent, StartupIntent, StartupRequest};
pub use runtime_icon::{
    playtest_game_name_from_payload, runtime_icon_for_current_exe,
    runtime_icon_for_playtest_payload,
};
pub use runtime_settings::{
    load_runtime_settings, load_runtime_settings_for_executable, save_runtime_settings,
    AudioSettings, RuntimeDisplayModesHandle, RuntimeSettings, RuntimeSettingsHandle,
    WindowSettings,
};
pub(crate) use runtime_settings::clamp_runtime_volume;
