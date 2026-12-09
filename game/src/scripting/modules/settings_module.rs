use crate::startup::{
    save_runtime_settings, RuntimeDisplayModesHandle, RuntimeSettings, RuntimeSettingsHandle,
};
use bishop::window::WindowMode;
use engine_core::audio::{push_audio_command, AudioCommand};
use engine_core::logging::omni_error;
use engine_core::scripting::lua_constants::{lua_engine, lua_files, lua_settings};
use engine_core::scripting::{LuaApi, LuaApiWriter, LuaModule};
use engine_core::{register_lua_api};
use mlua::prelude::LuaResult;
use mlua::{Lua, Table};
use std::io;
use std::rc::Rc;
use uuid::Uuid;

type RuntimeSettingsSaver = Rc<dyn Fn(Uuid, &RuntimeSettings) -> io::Result<()>>;

/// Runtime Lua module for reading and changing per-game preferences.
pub struct SettingsModule {
    settings: RuntimeSettingsHandle,
    display_modes: RuntimeDisplayModesHandle,
    game_id: Uuid,
    save: RuntimeSettingsSaver,
}

impl SettingsModule {
    /// Creates a settings module for the current game's shared preference state.
    pub fn new(
        settings: RuntimeSettingsHandle,
        display_modes: RuntimeDisplayModesHandle,
        game_id: Uuid,
    ) -> Self {
        Self {
            settings,
            display_modes,
            game_id,
            save: Rc::new(save_runtime_settings),
        }
    }

    #[cfg(test)]
    pub(crate) fn new_with_saver(
        settings: RuntimeSettingsHandle,
        display_modes: RuntimeDisplayModesHandle,
        game_id: Uuid,
        save: impl Fn(Uuid, &RuntimeSettings) -> io::Result<()> + 'static,
    ) -> Self {
        Self {
            settings,
            display_modes,
            game_id,
            save: Rc::new(save),
        }
    }

}

impl LuaModule for SettingsModule {
    fn register(&self, lua: &Lua) -> LuaResult<()> {
        let audio = self.settings.borrow().audio.clone();
        push_audio_command(AudioCommand::SetMasterVolume(audio.master_volume));
        push_audio_command(AudioCommand::SetMusicVolume(audio.music_volume));
        push_audio_command(AudioCommand::SetSfxVolume(audio.sfx_volume));
        let engine: Table = lua.globals().get(lua_engine::ENGINE)?;
        let settings = lua.create_table()?;
        let shared = self.settings.clone();
        settings.set(lua_settings::GET_MASTER_VOLUME, lua.create_function(move |_, ()| {
            Ok(shared.borrow().audio.master_volume)
        })?)?;

        let shared = self.settings.clone();
        let saver = self.save.clone();
        let game_id = self.game_id;
        settings.set(lua_settings::SET_MASTER_VOLUME, lua.create_function(move |_, value: f32| {
            let volume = crate::startup::clamp_runtime_volume(value);
            shared.borrow_mut().audio.master_volume = volume;
            push_audio_command(AudioCommand::SetMasterVolume(volume));
            persist_settings(saver.as_ref(), game_id, &shared)
        })?)?;

        let shared = self.settings.clone();
        settings.set(lua_settings::GET_MUSIC_VOLUME, lua.create_function(move |_, ()| {
            Ok(shared.borrow().audio.music_volume)
        })?)?;
        let shared = self.settings.clone();
        let saver = self.save.clone();
        let game_id = self.game_id;
        settings.set(lua_settings::SET_MUSIC_VOLUME, lua.create_function(move |_, value: f32| {
            let volume = crate::startup::clamp_runtime_volume(value);
            shared.borrow_mut().audio.music_volume = volume;
            push_audio_command(AudioCommand::SetMusicVolume(volume));
            persist_settings(saver.as_ref(), game_id, &shared)
        })?)?;

        let shared = self.settings.clone();
        settings.set(lua_settings::GET_SFX_VOLUME, lua.create_function(move |_, ()| {
            Ok(shared.borrow().audio.sfx_volume)
        })?)?;
        let shared = self.settings.clone();
        let saver = self.save.clone();
        let game_id = self.game_id;
        settings.set(lua_settings::SET_SFX_VOLUME, lua.create_function(move |_, value: f32| {
            let volume = crate::startup::clamp_runtime_volume(value);
            shared.borrow_mut().audio.sfx_volume = volume;
            push_audio_command(AudioCommand::SetSfxVolume(volume));
            persist_settings(saver.as_ref(), game_id, &shared)
        })?)?;

        let shared = self.settings.clone();
        settings.set(lua_settings::GET_WINDOW_MODE, lua.create_function(move |_, ()| {
            Ok(window_mode_name(shared.borrow().window.mode).to_string())
        })?)?;
        let shared = self.settings.clone();
        let saver = self.save.clone();
        let game_id = self.game_id;
        settings.set(lua_settings::SET_WINDOW_MODE, lua.create_function(move |_, mode: String| {
            shared.borrow_mut().window.mode = parse_window_mode(&mode)?;
            persist_settings(saver.as_ref(), game_id, &shared)
        })?)?;

        settings.set(lua_settings::GET_AVAILABLE_WINDOW_MODES, lua.create_function(|lua, ()| {
            let options = lua.create_table_with_capacity(available_window_modes().len(), 0)?;
            for (index, mode) in available_window_modes().iter().enumerate() {
                let option = lua.create_table()?;
                option.set(
                    lua_settings::WINDOW_MODE_OPTION_VALUE,
                    window_mode_name(*mode),
                )?;
                option.set(
                    lua_settings::WINDOW_MODE_OPTION_LABEL,
                    window_mode_label(*mode),
                )?;
                options.set(index + 1, option)?;
            }
            Ok(options)
        })?)?;

        let display_modes = self.display_modes.clone();
        settings.set(lua_settings::GET_AVAILABLE_RESOLUTIONS, lua.create_function(move |lua, ()| {
            let modes = display_modes.borrow();
            let resolutions = lua.create_table_with_capacity(modes.len(), 0)?;
            for (index, mode) in modes.iter().enumerate() {
                let resolution = lua.create_table()?;
                resolution.set(lua_settings::RESOLUTION_WIDTH, mode.width)?;
                resolution.set(lua_settings::RESOLUTION_HEIGHT, mode.height)?;
                resolutions.set(index + 1, resolution)?;
            }
            Ok(resolutions)
        })?)?;

        let shared = self.settings.clone();
        settings.set(lua_settings::GET_RESOLUTION, lua.create_function(move |_, ()| {
            let settings = shared.borrow();
            Ok((settings.window.width, settings.window.height))
        })?)?;
        let shared = self.settings.clone();
        let saver = self.save.clone();
        let game_id = self.game_id;
        settings.set(lua_settings::SET_RESOLUTION, lua.create_function(move |_, (width, height): (u32, u32)| {
            if width == 0 || height == 0 {
                return Err(mlua::Error::RuntimeError("resolution dimensions must be positive".to_string()));
            }
            {
                let mut settings = shared.borrow_mut();
                settings.window.width = width;
                settings.window.height = height;
            }
            persist_settings(saver.as_ref(), game_id, &shared)
        })?)?;

        engine.set(lua_settings::SETTINGS, settings)
    }
}

#[derive(Default)]
struct SettingsApi;
register_lua_api!(SettingsApi, lua_files::SETTINGS);

impl LuaApi for SettingsApi {
    fn emit_api(&self, out: &mut LuaApiWriter) {
        let settings_api = format!("{}.{}", lua_engine::ENGINE, lua_settings::SETTINGS);
        out.line("--- Runtime preferences shared by the current game.");
        out.line(&format!("{settings_api} = {{}}"));
        for (name, result) in [
            (lua_settings::GET_MASTER_VOLUME, "number"),
            (lua_settings::GET_MUSIC_VOLUME, "number"),
            (lua_settings::GET_SFX_VOLUME, "number"),
            (lua_settings::GET_WINDOW_MODE, "string"),
        ] {
            out.line(&format!("---@return {result}"));
            out.line(&format!("function {settings_api}.{name}() end"));
        }
        for (name, value_type) in [
            (lua_settings::SET_MASTER_VOLUME, "number"),
            (lua_settings::SET_MUSIC_VOLUME, "number"),
            (lua_settings::SET_SFX_VOLUME, "number"),
            (lua_settings::SET_WINDOW_MODE, "string"),
        ] {
            out.line(&format!("---@param value {value_type}"));
            out.line("---@return nil");
            out.line(&format!("function {settings_api}.{name}(value) end"));
        }
        out.line("---@class RuntimeWindowModeOption");
        out.line("---@field value string");
        out.line("---@field label string");
        out.line("---@return RuntimeWindowModeOption[]");
        out.line(&format!("function {settings_api}.{}() end", lua_settings::GET_AVAILABLE_WINDOW_MODES));
        out.line("---@class DisplayResolution");
        out.line("---@field width integer");
        out.line("---@field height integer");
        out.line("---@return DisplayResolution[]");
        out.line(&format!("function {settings_api}.{}() end", lua_settings::GET_AVAILABLE_RESOLUTIONS));
        out.line("---@return integer width");
        out.line("---@return integer height");
        out.line(&format!("function {settings_api}.{}() end", lua_settings::GET_RESOLUTION));
        out.line("---@param width integer");
        out.line("---@param height integer");
        out.line("---@return nil");
        out.line(&format!("function {settings_api}.{}(width, height) end", lua_settings::SET_RESOLUTION));
    }
}

fn persist_settings(
    save: &dyn Fn(Uuid, &RuntimeSettings) -> io::Result<()>,
    game_id: Uuid,
    settings: &RuntimeSettingsHandle,
) -> LuaResult<()> {
    let snapshot = settings.borrow().clone();
    save(game_id, &snapshot).map_err(|error| {
        omni_error!("Failed to save runtime settings: {error}");
        mlua::Error::external(error)
    })
}

#[cfg(target_arch = "wasm32")]
const AVAILABLE_WINDOW_MODES: &[WindowMode] = &[
    WindowMode::Windowed,
    WindowMode::BorderlessFullscreen,
];

#[cfg(not(target_arch = "wasm32"))]
const AVAILABLE_WINDOW_MODES: &[WindowMode] = &[
    WindowMode::Windowed,
    WindowMode::BorderlessFullscreen,
    WindowMode::ExclusiveFullscreen,
];

fn available_window_modes() -> &'static [WindowMode] {
    AVAILABLE_WINDOW_MODES
}

fn window_mode_label(mode: WindowMode) -> &'static str {
    match mode {
        WindowMode::Windowed => "Windowed",
        WindowMode::BorderlessFullscreen => "Borderless Fullscreen (desktop size)",
        WindowMode::ExclusiveFullscreen => "Exclusive Fullscreen (chosen size)",
    }
}

fn parse_window_mode(mode: &str) -> LuaResult<WindowMode> {
    match mode {
        lua_settings::WINDOW_MODE_WINDOWED => Ok(WindowMode::Windowed),
        lua_settings::WINDOW_MODE_BORDERLESS => Ok(WindowMode::BorderlessFullscreen),
        lua_settings::WINDOW_MODE_EXCLUSIVE => Ok(WindowMode::ExclusiveFullscreen),
        _ => Err(mlua::Error::RuntimeError(format!("unknown window mode '{mode}'"))),
    }
}

fn window_mode_name(mode: WindowMode) -> &'static str {
    match mode {
        WindowMode::Windowed => lua_settings::WINDOW_MODE_WINDOWED,
        WindowMode::BorderlessFullscreen => lua_settings::WINDOW_MODE_BORDERLESS,
        WindowMode::ExclusiveFullscreen => lua_settings::WINDOW_MODE_EXCLUSIVE,
    }
}

#[cfg(test)]
mod api_tests {
    use super::{SettingsApi, LuaApi, LuaApiWriter};
    use engine_core::scripting::lua_constants::{lua_engine, lua_settings};

    #[test]
    fn settings_api_documents_window_mode_as_string() {
        let mut writer = LuaApiWriter::default();
        SettingsApi.emit_api(&mut writer);
        let expected = format!(
            "---@param value string\n---@return nil\nfunction {}.{}.{}(value) end",
            lua_engine::ENGINE,
            lua_settings::SETTINGS,
            lua_settings::SET_WINDOW_MODE,
        );

        assert!(writer.buf.contains(&expected));
    }
}
