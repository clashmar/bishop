use crate::menu::{
    DropdownOption, LayoutChild, LayoutConfig, LayoutGroupElement, MenuBackground, MenuElement,
    MenuElementKind, MenuManager, MenuMode, MenuSettingBinding, MenuSettingControl, MenuTemplate,
    RuntimeSettingBinding,
};
use bishop::prelude::Rect;

#[test]
fn menu_runtime_setting_binding_survives_serialization() {
    let mut element = MenuElement::dropdown(
        "window_mode".to_string(),
        vec![DropdownOption {
            value: "windowed".to_string(),
            label: "Windowed".to_string(),
        }],
        "windowed".to_string(),
        Rect::new(0.0, 0.0, 0.2, 0.04),
    );
    element.setting_binding = Some(RuntimeSettingBinding::WindowMode);

    let serialized = ron::to_string(&element).unwrap();
    let restored: MenuElement = ron::from_str(&serialized).unwrap();

    assert_eq!(restored.setting_binding, Some(RuntimeSettingBinding::WindowMode));
    assert!(matches!(restored.kind, MenuElementKind::Dropdown(_)));
}

#[test]
fn menu_manager_lists_nested_runtime_setting_bindings() {
    let mut label = MenuElement::label("resolution".to_string(), Rect::default());
    label.name = "resolution_label".to_string();
    label.setting_binding = Some(RuntimeSettingBinding::WindowResolution);
    let mut dropdown = MenuElement::dropdown(
        "resolution".to_string(),
        Vec::new(),
        String::new(),
        Rect::default(),
    );
    dropdown.name = "resolution".to_string();
    dropdown.setting_binding = Some(RuntimeSettingBinding::WindowResolution);
    let root = MenuElement::layout_group(
        LayoutGroupElement {
            layout: LayoutConfig::default(),
            children: vec![
                LayoutChild { element: label, managed: true },
                LayoutChild { element: dropdown, managed: true },
            ],
            nav_targets: Default::default(),
        },
        Rect::default(),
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

    assert_eq!(
        manager.setting_bindings(),
        vec![
            MenuSettingBinding {
                menu_id: "settings".to_string(),
                element_name: "resolution_label".to_string(),
                setting: RuntimeSettingBinding::WindowResolution,
                control: None,
            },
            MenuSettingBinding {
                menu_id: "settings".to_string(),
                element_name: "resolution".to_string(),
                setting: RuntimeSettingBinding::WindowResolution,
                control: Some(MenuSettingControl::Dropdown {
                    key: "resolution".to_string(),
                }),
            },
        ]
    );
}
