use crate::startup::{RuntimeSettings, RuntimeSettingsHandle};
use bishop::window::WindowMode;
use engine_core::logging::omni_error;
use engine_core::menu::{
    drain_dropdown_events, drain_slider_events, DropdownOption, MenuManager, MenuSettingBinding,
    MenuSettingControl, RuntimeSettingBinding,
};
use engine_core::scripting::event_bus::EventBus;
use engine_core::scripting::lua_constants::{lua_engine, lua_menu, lua_settings};
use mlua::{Function, Lua, Table, Value, Variadic};
use std::collections::HashMap;

pub(crate) fn sync_bound_settings(
    menu_manager: &mut MenuManager,
    settings: &RuntimeSettingsHandle,
    lua: &Lua,
    last_synced_settings: &mut Option<RuntimeSettings>,
) {
    let settings_snapshot = settings.borrow().clone();
    if last_synced_settings.as_ref() == Some(&settings_snapshot) {
        return;
    }
    let bindings = menu_manager.setting_bindings();
    if bindings.is_empty() {
        *last_synced_settings = Some(settings_snapshot);
        return;
    }
    let needs_window_mode = bindings
        .iter()
        .any(|binding| binding.setting == RuntimeSettingBinding::WindowMode);
    let needs_resolution = bindings
        .iter()
        .any(|binding| binding.setting == RuntimeSettingBinding::WindowResolution);
    let setting_api = match settings_api(lua) {
        Ok(api) => api,
        Err(error) => {
            omni_error!("Could not access runtime settings API while syncing menus: {error}");
            return;
        }
    };
    let window_modes = if needs_window_mode {
        match dropdown_options(&setting_api, lua_settings::GET_AVAILABLE_WINDOW_MODES) {
            Ok(options) => options,
            Err(error) => {
                omni_error!("Could not load window mode options for settings menus: {error}");
                return;
            }
        }
    } else {
        Vec::new()
    };
    let resolutions = if needs_resolution {
        match resolution_options(&setting_api) {
            Ok(options) => options,
            Err(error) => {
                omni_error!("Could not load resolution options for settings menus: {error}");
                return;
            }
        }
    } else {
        Vec::new()
    };
    let window_mode = if needs_window_mode {
        match get_window_mode(&setting_api) {
            Ok(mode) => mode,
            Err(error) => {
                omni_error!("Could not read window mode for settings menus: {error}");
                return;
            }
        }
    } else {
        String::new()
    };
    let resolution_visible = settings_snapshot.window.mode != WindowMode::BorderlessFullscreen;

    for binding in bindings {
        match binding.setting {
            RuntimeSettingBinding::MasterVolume => {
                set_slider_value(menu_manager, &binding, settings_snapshot.audio.master_volume);
            }
            RuntimeSettingBinding::MusicVolume => {
                set_slider_value(menu_manager, &binding, settings_snapshot.audio.music_volume);
            }
            RuntimeSettingBinding::SfxVolume => {
                set_slider_value(menu_manager, &binding, settings_snapshot.audio.sfx_volume);
            }
            RuntimeSettingBinding::WindowMode => {
                if let Some(MenuSettingControl::Dropdown { key }) = binding.control {
                    menu_manager.set_dropdown_options(
                        &binding.menu_id,
                        &binding.element_name,
                        window_modes.clone(),
                    );
                    menu_manager.set_dropdown_value(key, window_mode.clone());
                }
            }
            RuntimeSettingBinding::WindowResolution => {
                menu_manager.set_setting_available(
                    &binding.menu_id,
                    &binding.element_name,
                    resolution_visible,
                );
                if let Some(MenuSettingControl::Dropdown { key }) = binding.control {
                    menu_manager.set_dropdown_options(
                        &binding.menu_id,
                        &binding.element_name,
                        resolutions.clone(),
                    );
                    menu_manager.set_dropdown_value(
                        key,
                        format!("{}x{}", settings_snapshot.window.width, settings_snapshot.window.height),
                    );
                }
            }
        }
    }
    *last_synced_settings = Some(settings_snapshot);
}

pub(crate) fn process_bound_setting_events(
    menu_manager: &MenuManager,
    lua: &Lua,
    event_bus: &EventBus,
) {
    let bindings = setting_bindings_by_key(menu_manager.setting_bindings());
    for (key, value) in drain_slider_events() {
        let Some(setting) = bindings.get(&key).copied() else {
            event_bus.emit(
                format!("{}{key}", lua_menu::SLIDER_EVENT_PREFIX),
                Variadic::from_iter([Value::Number(value as f64)]),
            );
            continue;
        };
        let setter = match setting {
            RuntimeSettingBinding::MasterVolume => lua_settings::SET_MASTER_VOLUME,
            RuntimeSettingBinding::MusicVolume => lua_settings::SET_MUSIC_VOLUME,
            RuntimeSettingBinding::SfxVolume => lua_settings::SET_SFX_VOLUME,
            _ => {
                omni_error!("Slider key '{key}' is bound to a non-slider runtime setting");
                continue;
            }
        };
        call_setting_setter(lua, setter, value);
    }

    for (key, value) in drain_dropdown_events() {
        let Some(setting) = bindings.get(&key).copied() else {
            emit_dropdown_event(lua, event_bus, key, value);
            continue;
        };
        match setting {
            RuntimeSettingBinding::WindowMode => {
                call_setting_setter(lua, lua_settings::SET_WINDOW_MODE, value);
            }
            RuntimeSettingBinding::WindowResolution => {
                let Some((width, height)) = parse_resolution(&value) else {
                    omni_error!("Dropdown key '{key}' returned an invalid resolution '{value}'");
                    continue;
                };
                call_resolution_setter(lua, width, height);
            }
            _ => omni_error!("Dropdown key '{key}' is bound to a non-dropdown runtime setting"),
        }
    }
}

fn set_slider_value(menu_manager: &mut MenuManager, binding: &MenuSettingBinding, value: f32) {
    if let Some(MenuSettingControl::Slider { key }) = &binding.control {
        menu_manager.set_slider_value(key.clone(), value);
    }
}

fn setting_bindings_by_key(
    bindings: Vec<MenuSettingBinding>,
) -> HashMap<String, RuntimeSettingBinding> {
    let mut by_key = HashMap::new();
    for binding in bindings {
        let Some((key, setting)) = binding.control.map(|control| match control {
            MenuSettingControl::Slider { key } | MenuSettingControl::Dropdown { key } => {
                (key, binding.setting)
            }
        }) else {
            continue;
        };
        if let Some(previous) = by_key.insert(key.clone(), setting) {
            if previous != setting {
                omni_error!("Menu key '{key}' has conflicting runtime settings bindings");
            }
        }
    }
    by_key
}

fn settings_api(lua: &Lua) -> mlua::Result<Table> {
    let engine: Table = lua.globals().get(lua_engine::ENGINE)?;
    engine.get(lua_settings::SETTINGS)
}

fn dropdown_options(settings: &Table, api: &str) -> mlua::Result<Vec<DropdownOption>> {
    let get_options: Function = settings.get(api)?;
    let options: Table = get_options.call(())?;
    options
        .sequence_values::<Table>()
        .map(|option| {
            let option = option?;
            Ok(DropdownOption {
                value: option.get(lua_settings::WINDOW_MODE_OPTION_VALUE)?,
                label: option.get(lua_settings::WINDOW_MODE_OPTION_LABEL)?,
            })
        })
        .collect()
}

fn resolution_options(settings: &Table) -> mlua::Result<Vec<DropdownOption>> {
    let get_options: Function = settings.get(lua_settings::GET_AVAILABLE_RESOLUTIONS)?;
    let options: Table = get_options.call(())?;
    options
        .sequence_values::<Table>()
        .map(|resolution| {
            let resolution = resolution?;
            let width = resolution.get::<u32>(lua_settings::RESOLUTION_WIDTH)?;
            let height = resolution.get::<u32>(lua_settings::RESOLUTION_HEIGHT)?;
            Ok(DropdownOption {
                value: format!("{width}x{height}"),
                label: format!("{width} x {height}"),
            })
        })
        .collect()
}

fn get_window_mode(settings: &Table) -> mlua::Result<String> {
    let get_window_mode: Function = settings.get(lua_settings::GET_WINDOW_MODE)?;
    get_window_mode.call(())
}

fn call_setting_setter<T>(lua: &Lua, setter_name: &str, value: T)
where
    T: mlua::IntoLua,
{
    let result = settings_api(lua)
        .and_then(|settings| settings.get::<Function>(setter_name))
        .and_then(|setter| setter.call::<()>(value));
    if let Err(error) = result {
        omni_error!("Could not apply runtime setting '{setter_name}': {error}");
    }
}

fn call_resolution_setter(lua: &Lua, width: u32, height: u32) {
    let result = settings_api(lua)
        .and_then(|settings| settings.get::<Function>(lua_settings::SET_RESOLUTION))
        .and_then(|setter| setter.call::<()>((width, height)));
    if let Err(error) = result {
        omni_error!("Could not apply runtime setting '{}': {error}", lua_settings::SET_RESOLUTION);
    }
}

fn emit_dropdown_event(lua: &Lua, event_bus: &EventBus, key: String, value: String) {
    match lua.create_string(&value) {
        Ok(value) => event_bus.emit(
            format!("{}{key}", lua_menu::DROPDOWN_EVENT_PREFIX),
            Variadic::from_iter([Value::String(value)]),
        ),
        Err(error) => omni_error!("Failed to create dropdown event value: {error}"),
    }
}

fn parse_resolution(value: &str) -> Option<(u32, u32)> {
    let (width, height) = value.split_once('x')?;
    let width = width.parse().ok()?;
    let height = height.parse().ok()?;
    (width > 0 && height > 0).then_some((width, height))
}
