use crate::scripting::modules::settings_module::SettingsModule;
use crate::startup::{AudioSettings, RuntimeSettings, WindowSettings};
use bishop::window::{DisplayMode, WindowMode};
use engine_core::audio::command_queue::drain_audio_commands;
use engine_core::audio::AudioCommand;
use engine_core::scripting::lua_constants::{lua_engine, lua_settings};
use engine_core::scripting::LuaModule;
use mlua::{Function, Lua, Table};
use std::cell::RefCell;
use std::rc::Rc;
use uuid::Uuid;

type SettingsModuleTestState = (
    Lua,
    Rc<RefCell<RuntimeSettings>>,
    Rc<RefCell<Vec<RuntimeSettings>>>,
);

fn registered_settings_module() -> SettingsModuleTestState {
    registered_settings_module_with_modes(Vec::new())
}

fn registered_settings_module_with_modes(
    display_modes: Vec<DisplayMode>,
) -> SettingsModuleTestState {
    let settings = Rc::new(RefCell::new(RuntimeSettings {
        window: WindowSettings::default(),
        audio: AudioSettings::default(),
    }));
    let saved = Rc::new(RefCell::new(Vec::new()));
    let saved_clone = saved.clone();
    let module = SettingsModule::new_with_saver(
        settings.clone(),
        Rc::new(RefCell::new(display_modes)),
        Uuid::new_v4(),
        move |_game_id: Uuid, settings: &RuntimeSettings| {
            saved_clone.borrow_mut().push(settings.clone());
            Ok(())
        },
    );
    let lua = Lua::new();
    lua.globals()
        .set(lua_engine::ENGINE, lua.create_table().unwrap())
        .unwrap();
    module.register(&lua).unwrap();
    (lua, settings, saved)
}

#[test]
fn registering_settings_module_applies_saved_audio_volumes() {
    let (_lua, settings, _saved) = registered_settings_module();
    let settings = settings.borrow();
    let commands = drain_audio_commands();
    assert!(matches!(
        commands.as_slice(),
        [
            AudioCommand::SetMasterVolume(master),
            AudioCommand::SetMusicVolume(music),
            AudioCommand::SetSfxVolume(sfx),
        ] if *master == settings.audio.master_volume
            && *music == settings.audio.music_volume
            && *sfx == settings.audio.sfx_volume
    ));
}

#[test]
fn setting_master_volume_updates_shared_state_audio_and_persistence() {
    let (lua, settings, saved) = registered_settings_module();
    let _ = drain_audio_commands();
    lua.load(format!(
        "engine.{}.{}(0.35)",
        lua_settings::SETTINGS,
        lua_settings::SET_MASTER_VOLUME,
    ))
    .exec()
    .unwrap();

    assert_eq!(settings.borrow().audio.master_volume, 0.35);
    assert_eq!(saved.borrow().last().unwrap().audio.master_volume, 0.35);
    assert!(matches!(
        drain_audio_commands().as_slice(),
        [AudioCommand::SetMasterVolume(value)] if *value == 0.35
    ));
}

#[test]
fn available_resolutions_returns_display_dimensions_in_order() {
    let (lua, _settings, _saved) = registered_settings_module_with_modes(vec![
        DisplayMode {
            width: 1280,
            height: 720,
            refresh_rate_millihertz: 60000,
        },
        DisplayMode {
            width: 1920,
            height: 1080,
            refresh_rate_millihertz: 60000,
        },
    ]);
    let engine: Table = lua.globals().get(lua_engine::ENGINE).unwrap();
    let settings: Table = engine.get(lua_settings::SETTINGS).unwrap();
    let get_resolutions: Function = settings
        .get(lua_settings::GET_AVAILABLE_RESOLUTIONS)
        .unwrap();
    let resolutions: Table = get_resolutions.call(()).unwrap();
    let first: Table = resolutions.get(1).unwrap();
    let second: Table = resolutions.get(2).unwrap();

    assert_eq!(first.get::<u32>(lua_settings::RESOLUTION_WIDTH).unwrap(), 1280);
    assert_eq!(first.get::<u32>(lua_settings::RESOLUTION_HEIGHT).unwrap(), 720);
    assert_eq!(second.get::<u32>(lua_settings::RESOLUTION_WIDTH).unwrap(), 1920);
    assert_eq!(second.get::<u32>(lua_settings::RESOLUTION_HEIGHT).unwrap(), 1080);
}

#[test]
fn available_window_modes_returns_only_platform_supported_choices() {
    let (lua, _settings, _saved) = registered_settings_module();
    let engine: Table = lua.globals().get(lua_engine::ENGINE).unwrap();
    let settings: Table = engine.get(lua_settings::SETTINGS).unwrap();
    let get_modes: Function = settings
        .get(lua_settings::GET_AVAILABLE_WINDOW_MODES)
        .unwrap();
    let modes: Table = get_modes.call(()).unwrap();
    let values = modes
        .sequence_values::<Table>()
        .map(|entry| entry.unwrap().get::<String>(lua_settings::WINDOW_MODE_OPTION_VALUE).unwrap())
        .collect::<Vec<_>>();

    #[cfg(target_arch = "wasm32")]
    assert_eq!(
        values,
        vec![
            lua_settings::WINDOW_MODE_WINDOWED,
            lua_settings::WINDOW_MODE_BORDERLESS,
        ]
    );
    #[cfg(not(target_arch = "wasm32"))]
    assert_eq!(
        values,
        vec![
            lua_settings::WINDOW_MODE_WINDOWED,
            lua_settings::WINDOW_MODE_BORDERLESS,
            lua_settings::WINDOW_MODE_EXCLUSIVE,
        ]
    );
}

#[test]
fn setting_window_mode_and_resolution_persist_without_live_resize() {
    let (lua, settings, saved) = registered_settings_module();
    lua.load(format!(
        "engine.{}.{}('{}'); engine.{}.{}(1280, 720)",
        lua_settings::SETTINGS,
        lua_settings::SET_WINDOW_MODE,
        lua_settings::WINDOW_MODE_WINDOWED,
        lua_settings::SETTINGS,
        lua_settings::SET_RESOLUTION,
    ))
    .exec()
    .unwrap();

    let settings = settings.borrow();
    assert_eq!(settings.window.mode, WindowMode::Windowed);
    assert_eq!((settings.window.width, settings.window.height), (1280, 720));
    assert_eq!(saved.borrow().last().unwrap().window.mode, WindowMode::Windowed);
    assert_eq!(
        (saved.borrow().last().unwrap().window.width, saved.borrow().last().unwrap().window.height),
        (1280, 720),
    );
}
