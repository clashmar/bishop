use super::element_kind::ElementKind;
use super::menu_element::{MenuElement, MenuElementKind, MenuEnabledWhen};
use crate::menu::menu_builder::MenuAction;
use crate::menu::runtime::RenderEnv;
use crate::menu::{push_dropdown_event, NavTargets, Navigable};
use bishop::prelude::Rect;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use widgets::{Dropdown, Widget, WidgetId, with_theme};

/// An option's stable value and user-facing label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropdownOption {
    /// Value reported when this option is selected.
    pub value: String,
    /// Text shown for this option.
    pub label: String,
}

impl Display for DropdownOption {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.label)
    }
}

/// A menu dropdown that emits the selected option value under its key.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DropdownElement {
    /// Event key used when an option is selected.
    pub key: String,
    /// Available values and their visible labels.
    #[serde(default)]
    pub options: Vec<DropdownOption>,
    /// Selected value when no runtime value has been set.
    #[serde(default)]
    pub default_value: String,
    /// Identifier used to maintain this dropdown's popup state.
    #[serde(skip)]
    pub widget_id: WidgetId,
    /// Navigation targets for directional focus movement.
    pub nav_targets: NavTargets,
}

impl Navigable for DropdownElement {
    fn nav_targets(&self) -> &NavTargets {
        &self.nav_targets
    }

    fn nav_targets_mut(&mut self) -> &mut NavTargets {
        &mut self.nav_targets
    }

    fn from_element(element: &MenuElement) -> Option<&Self> {
        match &element.kind {
            MenuElementKind::Dropdown(dropdown) => Some(dropdown),
            _ => None,
        }
    }

    fn wrap_into_element(self) -> MenuElementKind {
        MenuElementKind::Dropdown(self)
    }
}

impl ElementKind for DropdownElement {
    fn kind_name(&self) -> &'static str {
        Self::KIND_NAME
    }

    fn default_rect(&self) -> Rect {
        Rect::new(0.0, 0.0, 0.3, 0.06)
    }

    fn is_focusable(&self) -> bool {
        true
    }

    fn wrap(&self, name: String) -> MenuElement {
        MenuElement {
            name,
            kind: MenuElementKind::Dropdown(Self::default()),
            rect: self.default_rect(),
            enabled: true,
            enabled_when: MenuEnabledWhen::Always,
            setting_binding: None,
            visible: true,
            z_order: 0,
            class: None,
            style_id: None,
        }
    }
}

pub(crate) fn update_dropdown_selection(
    dropdown_values: &mut HashMap<String, String>,
    key: String,
    value: String,
) {
    dropdown_values.insert(key.clone(), value.clone());
    push_dropdown_event(key, value);
}

impl DropdownElement {
    /// Name used to identify this menu element kind.
    pub const KIND_NAME: &'static str = "Dropdown";

    pub(crate) fn render<C: bishop::BishopContext>(
        &self,
        ctx: &mut C,
        element: &MenuElement,
        screen_rect: Rect,
        is_focused: bool,
        env: &mut RenderEnv<'_>,
    ) -> Option<MenuAction> {
        let selected_value = env
            .dropdown_values
            .get(&self.key)
            .cloned()
            .unwrap_or_else(|| self.default_value.clone());
        let selected_option = self
            .options
            .iter()
            .find(|option| option.value == selected_value)
            .or_else(|| self.options.first());
        if let Some(option) = selected_option
            && option.value != selected_value
        {
            env.dropdown_values
                .insert(self.key.clone(), option.value.clone());
        }
        let selected_label = selected_option.map_or("", |option| option.label.as_str());
        if let Some(option) = Dropdown::new(
            self.widget_id,
            screen_rect,
            selected_label,
            &self.options,
            |option| option.label.clone(),
        )
        .blocked(!element.enabled)
        .apply_selectors(element.class.as_deref(), element.style_id.as_deref())
        .show(ctx)
        {
            update_dropdown_selection(env.dropdown_values, self.key.clone(), option.value);
        }
        if is_focused {
            ctx.draw_rectangle_lines(
                screen_rect.x,
                screen_rect.y,
                screen_rect.w,
                screen_rect.h,
                2.0,
                with_theme(|theme| theme.highlight),
            );
        }
        None
    }
}
