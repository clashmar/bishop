use super::MenuManager;
use crate::menu::elements::dropdown::update_dropdown_selection;
use crate::menu::{DropdownOption, MenuElementKind};

impl MenuManager {
    /// Replaces the options for a named dropdown in a menu.
    pub fn set_dropdown_options(
        &mut self,
        menu_id: &str,
        element_name: &str,
        options: Vec<DropdownOption>,
    ) -> bool {
        let Some(element) = self
            .templates
            .get_mut(menu_id)
            .and_then(|template| super::find_named_element_mut(&mut template.elements, element_name))
        else {
            return false;
        };
        let MenuElementKind::Dropdown(dropdown) = &mut element.kind else {
            return false;
        };
        let key = dropdown.key.clone();
        dropdown.options = options;
        let fallback_value = dropdown
            .options
            .first()
            .map(|option| option.value.clone())
            .unwrap_or_default();
        let has_selection = dropdown
            .options
            .iter()
            .any(|option| self.dropdown_values.get(&key) == Some(&option.value));
        if !has_selection {
            self.dropdown_values.insert(key, fallback_value);
        }
        true
    }

    /// Sets the selected option for every dropdown using the given key.
    pub fn set_dropdown_value(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.dropdown_values.insert(key.into(), value.into());
    }

    /// Returns the selected value for a dropdown key.
    pub fn dropdown_value(&self, key: &str) -> Option<&str> {
        self.dropdown_values.get(key).map(String::as_str)
    }

    pub(super) fn select_dropdown_value(&mut self, key: &str, value: String) {
        update_dropdown_selection(&mut self.dropdown_values, key.to_string(), value);
    }

}

pub(super) fn next_dropdown_value(
    current: Option<&str>,
    default_value: &str,
    options: &[DropdownOption],
    direction: i8,
) -> Option<String> {
    if options.is_empty() {
        return None;
    }
    let current = current
        .filter(|value| options.iter().any(|option| option.value == *value))
        .or_else(|| {
            options
                .iter()
                .any(|option| option.value == default_value)
                .then_some(default_value)
        })
        .or_else(|| options.first().map(|option| option.value.as_str()));
    let current_index = current.and_then(|value| options.iter().position(|option| option.value == value));
    let next_index = match (current_index, direction.is_positive()) {
        (Some(index), true) => (index + 1) % options.len(),
        (Some(0), false) => options.len() - 1,
        (Some(index), false) => index - 1,
        (None, true) => 0,
        (None, false) => options.len() - 1,
    };
    Some(options[next_index].value.clone())
}

#[cfg(test)]
#[path = "../tests/dropdown_tests.rs"]
mod tests;
