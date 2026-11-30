use super::*;
use crate::menu::{MenuBackground, MenuElement, MenuMode, MenuTemplate, RuntimeSettingBinding};
use bishop::prelude::Rect;

#[test]
fn setting_availability_hides_and_restores_authored_elements() {
    let mut label = MenuElement::label("resolution".to_string(), Rect::default());
    label.name = "resolution_label".to_string();
    label.setting_binding = Some(RuntimeSettingBinding::WindowResolution);
    let template = MenuTemplate {
        id: "settings".to_string(),
        background: MenuBackground::None,
        elements: vec![label],
        mode: MenuMode::FrontEnd,
        on_open: String::new(),
    };
    let mut manager = MenuManager::new();
    manager.register_template(template);
    manager.open_menu("settings");

    manager.set_setting_available("settings", "resolution_label", false);
    assert!(!manager.displayed_template("settings").unwrap().elements[0].visible);
    assert!(manager.get_template("settings").unwrap().elements[0].visible);

    manager.set_setting_available("settings", "resolution_label", true);
    assert!(manager.displayed_template("settings").unwrap().elements[0].visible);
}
