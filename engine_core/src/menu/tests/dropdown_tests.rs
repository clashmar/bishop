use super::*;
use bishop::prelude::Rect;
use crate::menu::{drain_dropdown_events, MenuElement, MenuTemplate};

fn option(value: &str, label: &str) -> DropdownOption {
    DropdownOption {
        value: value.to_string(),
        label: label.to_string(),
    }
}

fn template_with_dropdown(options: Vec<DropdownOption>) -> MenuTemplate {
    let mut template = MenuTemplate::new("choices".to_string());
    let mut dropdown = MenuElement::dropdown(
        "choice".to_string(),
        options,
        "first".to_string(),
        Rect::new(0.0, 0.0, 1.0, 0.1),
    );
    dropdown.name = "choice".to_string();
    template.elements.push(dropdown);
    template
}

#[test]
fn dropdown_element_round_trips_generic_values_and_labels() {
    let template = template_with_dropdown(vec![option("one", "First choice")]);

    let encoded = ron::to_string(&template).unwrap();
    let decoded: MenuTemplate = ron::from_str(&encoded).unwrap();
    let MenuElementKind::Dropdown(dropdown) = &decoded.elements[0].kind else {
        unreachable!();
    };

    assert_eq!(dropdown.options, vec![option("one", "First choice")]);
    assert_eq!(dropdown.default_value, "first");
}

#[test]
fn setting_dropdown_options_preserves_valid_selection_without_events() {
    let mut manager = MenuManager::new();
    manager.register_template(template_with_dropdown(vec![
        option("first", "First"),
        option("second", "Second"),
    ]));
    manager.set_dropdown_value("choice", "second");

    let changed = manager.set_dropdown_options(
        "choices",
        "choice",
        vec![option("second", "Second choice"), option("third", "Third")],
    );

    assert!(changed);
    assert_eq!(manager.dropdown_values.get("choice"), Some(&"second".to_string()));
    assert!(drain_dropdown_events().is_empty());
}

#[test]
fn replacing_options_chooses_a_valid_fallback_when_selection_is_removed() {
    let mut manager = MenuManager::new();
    manager.register_template(template_with_dropdown(vec![option("first", "First")]));
    manager.set_dropdown_value("choice", "removed");

    let changed = manager.set_dropdown_options(
        "choices",
        "choice",
        vec![option("next", "Next")],
    );

    assert!(changed);
    assert_eq!(manager.dropdown_values.get("choice"), Some(&"next".to_string()));
    assert!(drain_dropdown_events().is_empty());
}

#[test]
fn keyboard_cycle_changes_selection_and_dispatches_generic_event() {
    let mut manager = MenuManager::new();
    manager.set_dropdown_value("inventory_action", "use");
    let options = vec![option("use", "Use"), option("equip", "Equip")];

    let next = next_dropdown_value(Some("use"), "use", &options, 1).unwrap();
    manager.select_dropdown_value("inventory_action", next);

    assert_eq!(manager.dropdown_values.get("inventory_action"), Some(&"equip".to_string()));
    assert_eq!(
        drain_dropdown_events(),
        vec![("inventory_action".to_string(), "equip".to_string())]
    );
}

#[test]
fn keyboard_cycle_uses_default_value_when_no_runtime_selection_exists() {
    let mut manager = MenuManager::new();
    let options = vec![option("use", "Use"), option("equip", "Equip")];

    let next = next_dropdown_value(None, "use", &options, 1).unwrap();
    manager.set_dropdown_value("inventory_action", next);

    assert_eq!(manager.dropdown_values.get("inventory_action"), Some(&"equip".to_string()));
}

#[test]
fn selecting_dropdown_value_updates_state_and_dispatches_generic_event() {
    let mut manager = MenuManager::new();
    manager.set_dropdown_value("inventory_action", "use");

    manager.select_dropdown_value("inventory_action", "equip".to_string());

    assert_eq!(manager.dropdown_values.get("inventory_action"), Some(&"equip".to_string()));
    assert_eq!(
        drain_dropdown_events(),
        vec![("inventory_action".to_string(), "equip".to_string())]
    );
}
