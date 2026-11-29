use super::MenuManager;
use crate::menu::{MenuElement, MenuElementKind, RuntimeSettingBinding};

/// Identifies a menu element linked to a runtime setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuSettingBinding {
    /// Menu containing the bound element.
    pub menu_id: String,
    /// Name of the bound element.
    pub element_name: String,
    /// Runtime preference represented by the element.
    pub setting: RuntimeSettingBinding,
    /// Value control associated with the binding, if any.
    pub control: Option<MenuSettingControl>,
}

/// Identifies a value control used by a runtime setting binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuSettingControl {
    Slider {
        /// Slider event key.
        key: String,
    },
    Dropdown {
        /// Dropdown event key.
        key: String,
    },
}

impl MenuManager {
    /// Returns all runtime setting bindings in registered menu templates.
    pub fn setting_bindings(&self) -> Vec<MenuSettingBinding> {
        let mut bindings = Vec::new();
        for template in self.templates.values() {
            collect_bindings(&template.id, &template.elements, &mut bindings);
        }
        bindings
    }

    /// Sets whether a bound setting is available for a named menu element.
    pub fn set_setting_available(&mut self, menu_id: &str, element_name: &str, available: bool) {
        let key = (menu_id.to_string(), element_name.to_string());
        if self.setting_availability.insert(key, available) == Some(available) {
            return;
        }
        if self.menu_stack.last().is_some_and(|active| active == menu_id)
            && let Some(template) = self.displayed_template(menu_id)
        {
            self.focus.reset(&template);
        }
    }

    /// Returns whether a bound setting is available for a named menu element.
    pub fn setting_is_available(&self, menu_id: &str, element_name: &str) -> bool {
        self.setting_availability
            .get(&(menu_id.to_string(), element_name.to_string()))
            .copied()
            .unwrap_or(true)
    }
}

fn collect_bindings(menu_id: &str, elements: &[MenuElement], bindings: &mut Vec<MenuSettingBinding>) {
    for element in elements {
        collect_element_binding(menu_id, element, bindings);
    }
}

fn collect_element_binding(menu_id: &str, element: &MenuElement, bindings: &mut Vec<MenuSettingBinding>) {
    if let Some(setting) = element.setting_binding {
        let control = match &element.kind {
            MenuElementKind::Slider(slider) => Some(MenuSettingControl::Slider {
                key: slider.key.clone(),
            }),
            MenuElementKind::Dropdown(dropdown) => Some(MenuSettingControl::Dropdown {
                key: dropdown.key.clone(),
            }),
            _ => None,
        };
        bindings.push(MenuSettingBinding {
            menu_id: menu_id.to_string(),
            element_name: element.name.clone(),
            setting,
            control,
        });
    }
    if let MenuElementKind::LayoutGroup(group) = &element.kind {
        for child in &group.children {
            collect_element_binding(menu_id, &child.element, bindings);
        }
    }
}
