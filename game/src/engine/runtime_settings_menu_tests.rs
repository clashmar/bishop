use super::runtime_settings_menu::{process_bound_setting_events, sync_bound_settings};
use crate::scripting::modules::settings_module::SettingsModule;
use crate::startup::{AudioSettings, RuntimeSettings, WindowSettings};
use bishop::window::{DisplayMode, WindowMode};
use engine_core::menu::{
    drain_dropdown_events, drain_slider_events, push_dropdown_event, push_slider_event,
    LayoutChild, LayoutConfig, LayoutGroupElement, MenuBackground, MenuElement,
    MenuManager, MenuMode, MenuTemplate, RuntimeSettingBinding,
};
use engine_core::scripting::lua_constants::{lua_engine, lua_menu, lua_settings};
use engine_core::scripting::{EventBus, LuaModule};
use mlua::Lua;
use std::cell::RefCell;
use std::rc::Rc;
use uuid::Uuid;

fn runtime_settings_lua(
    settings: Rc<RefCell<RuntimeSettings>>,
    saved: Rc<RefCell<Vec<RuntimeSettings>>>,
) -> Lua {
    let saved = saved.clone();
    let module = SettingsModule::new_with_saver(
        settings,
        Rc::new(RefCell::new(vec![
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
        ])),
        Uuid::new_v4(),
        move |_game_id, settings| {
            saved.borrow_mut().push(settings.clone());
            Ok(())
        },
    );
    let lua = Lua::new();
    lua.globals()
        .set(lua_engine::ENGINE, lua.create_table().unwrap())
        .unwrap();
    module.register(&lua).unwrap();
    lua
}

fn settings_menu() -> MenuManager {
    let mut master = MenuElement::slider(
        "Master".to_string(),
        "master_volume".to_string(),
        0.0,
        1.0,
        0.05,
        1.0,
        Default::default(),
    );
    master.setting_binding = Some(RuntimeSettingBinding::MasterVolume);
    let mut mode = MenuElement::dropdown(
        "window_mode".to_string(),
        Vec::new(),
        String::new(),
        Default::default(),
    );
    mode.name = "window_mode".to_string();
    mode.setting_binding = Some(RuntimeSettingBinding::WindowMode);
    let mut resolution_label = MenuElement::label("Resolution".to_string(), Default::default());
    resolution_label.name = "resolution_label".to_string();
    resolution_label.setting_binding = Some(RuntimeSettingBinding::WindowResolution);
    let mut resolution = MenuElement::dropdown(
        "resolution".to_string(),
        Vec::new(),
        String::new(),
        Default::default(),
    );
    resolution.name = "resolution".to_string();
    resolution.setting_binding = Some(RuntimeSettingBinding::WindowResolution);
    let root = MenuElement::layout_group(
        LayoutGroupElement {
            layout: LayoutConfig::default(),
            children: [master, mode, resolution_label, resolution]
                .into_iter()
                .map(|element| LayoutChild {
                    element,
                    managed: true,
                })
                .collect(),
            nav_targets: Default::default(),
        },
        Default::default(),
    );
    let template = MenuTemplate {
        id: "settings".to_string(),
        background: MenuBackground::None,
        elements: vec![root],
        mode: MenuMode::FrontEnd,
        on_open: String::new(),
    };
    let mut manager = MenuManager::new();
    manager.register_template(template);
    manager
}

#[test]
fn syncing_bound_settings_populates_controls_and_hides_unused_resolution() {
    let settings = Rc::new(RefCell::new(RuntimeSettings {
        window: WindowSettings {
            mode: WindowMode::BorderlessFullscreen,
            width: 1920,
            height: 1080,
        },
        audio: AudioSettings {
            master_volume: 0.4,
            ..AudioSettings::default()
        },
    }));
    let saved = Rc::new(RefCell::new(Vec::new()));
    let lua = runtime_settings_lua(settings.clone(), saved);
    let mut manager = settings_menu();
    let mut last_synced_settings = None;

    sync_bound_settings(&mut manager, &settings, &lua, &mut last_synced_settings);

    assert_eq!(manager.slider_value("master_volume"), Some(0.4));
    assert_eq!(manager.dropdown_value("window_mode"), Some(lua_settings::WINDOW_MODE_BORDERLESS));
    assert_eq!(manager.dropdown_value("resolution"), Some("1920x1080"));
    assert!(!manager.setting_is_available("settings", "resolution_label"));
    let template = manager.get_template("settings").unwrap();
    let engine_core::menu::MenuElementKind::LayoutGroup(group) = &template.elements[0].kind else {
        panic!("settings menu root should be a layout group");
    };
    let engine_core::menu::MenuElementKind::Dropdown(mode) = &group.children[1].element.kind else {
        panic!("window mode should use a dropdown");
    };
    assert_eq!(mode.options.len(), 3);
    let engine_core::menu::MenuElementKind::Dropdown(resolution) = &group.children[3].element.kind else {
        panic!("resolution should use a dropdown");
    };
    assert_eq!(resolution.options.len(), 2);
    assert!(!manager.setting_is_available("settings", "resolution"));

    settings.borrow_mut().window.mode = WindowMode::Windowed;
    sync_bound_settings(&mut manager, &settings, &lua, &mut last_synced_settings);
    assert!(manager.setting_is_available("settings", "resolution_label"));
    assert!(manager.setting_is_available("settings", "resolution"));
}

#[test]
fn bound_menu_events_update_and_persist_runtime_settings() {
    let _ = drain_slider_events();
    let _ = drain_dropdown_events();
    let settings = Rc::new(RefCell::new(RuntimeSettings::default()));
    let saved = Rc::new(RefCell::new(Vec::new()));
    let lua = runtime_settings_lua(settings.clone(), saved.clone());
    let manager = settings_menu();
    let event_bus = EventBus::default();

    push_slider_event("master_volume".to_string(), 0.35);
    push_dropdown_event("window_mode".to_string(), lua_settings::WINDOW_MODE_WINDOWED.to_string());
    push_dropdown_event("resolution".to_string(), "1280x720".to_string());
    process_bound_setting_events(&manager, &lua, &event_bus);

    assert_eq!(settings.borrow().audio.master_volume, 0.35);
    assert_eq!(settings.borrow().window.mode, WindowMode::Windowed);
    assert_eq!((settings.borrow().window.width, settings.borrow().window.height), (1280, 720));
    assert_eq!(saved.borrow().len(), 3);
    assert_eq!(saved.borrow().last().unwrap().window.width, 1280);
}

#[test]
fn unbound_dropdown_event_is_still_forwarded_to_game_scripts() {
    let _ = drain_dropdown_events();
    let lua = Lua::new();
    lua.globals().set("selected_value", "").unwrap();
    let event_bus = EventBus::default();
    let callback = lua
        .create_function(|lua, value: String| lua.globals().set("selected_value", value))
        .unwrap();
    event_bus.on(format!("{}game_choice", lua_menu::DROPDOWN_EVENT_PREFIX), callback);
    push_dropdown_event("game_choice".to_string(), "selected".to_string());
    process_bound_setting_events(&settings_menu(), &lua, &event_bus);

    assert_eq!(lua.globals().get::<String>("selected_value").unwrap(), "selected");
    assert!(drain_dropdown_events().is_empty());
}
