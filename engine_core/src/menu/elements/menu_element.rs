use super::button::ButtonElement;
use super::dropdown::{DropdownElement, DropdownOption};
use super::element_kind::ElementKind;
use super::label::LabelElement;
use super::layout_group::LayoutGroupElement;
use super::panel::PanelElement;
use super::slider::SliderElement;
use crate::menu::menu_builder::MenuAction;
use bishop::prelude::*;
use serde::{Deserialize, Serialize};

/// Different kinds of menu elements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MenuElementKind {
    Label(LabelElement),
    Button(ButtonElement),
    Panel(PanelElement),
    LayoutGroup(LayoutGroupElement),
    Slider(SliderElement),
    Dropdown(DropdownElement),
}

impl ElementKind for MenuElementKind {
    fn kind_name(&self) -> &'static str {
        match self {
            MenuElementKind::Label(l) => l.kind_name(),
            MenuElementKind::Button(b) => b.kind_name(),
            MenuElementKind::Panel(p) => p.kind_name(),
            MenuElementKind::LayoutGroup(g) => g.kind_name(),
            MenuElementKind::Slider(s) => s.kind_name(),
            MenuElementKind::Dropdown(dropdown) => dropdown.kind_name(),
        }
    }

    fn default_rect(&self) -> Rect {
        match self {
            MenuElementKind::Label(l) => l.default_rect(),
            MenuElementKind::Button(b) => b.default_rect(),
            MenuElementKind::Panel(p) => p.default_rect(),
            MenuElementKind::LayoutGroup(g) => g.default_rect(),
            MenuElementKind::Slider(s) => s.default_rect(),
            MenuElementKind::Dropdown(dropdown) => dropdown.default_rect(),
        }
    }

    fn is_focusable(&self) -> bool {
        match self {
            MenuElementKind::Button(b) => b.is_focusable(),
            MenuElementKind::Slider(s) => s.is_focusable(),
            MenuElementKind::Dropdown(dropdown) => dropdown.is_focusable(),
            MenuElementKind::LayoutGroup(g) => g.is_focusable(),
            _ => false,
        }
    }

    fn wrap(&self, name: String) -> MenuElement {
        match self {
            MenuElementKind::Label(l) => l.wrap(name),
            MenuElementKind::Button(b) => b.wrap(name),
            MenuElementKind::Panel(p) => p.wrap(name),
            MenuElementKind::LayoutGroup(g) => g.wrap(name),
            MenuElementKind::Slider(s) => s.wrap(name),
            MenuElementKind::Dropdown(dropdown) => dropdown.wrap(name),
        }
    }
}

/// Runtime preference that an existing menu element can display and edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeSettingBinding {
    /// Displays and updates the master audio volume.
    MasterVolume,
    /// Displays and updates the music volume.
    MusicVolume,
    /// Displays and updates the sound-effects volume.
    SfxVolume,
    /// Displays and updates the window display mode.
    WindowMode,
    /// Displays and updates the preferred window resolution.
    WindowResolution,
}

impl RuntimeSettingBinding {
    /// Returns the label shown for this binding in the menu editor.
    pub fn ui_label(self) -> &'static str {
        match self {
            Self::MasterVolume => "Master Volume",
            Self::MusicVolume => "Music Volume",
            Self::SfxVolume => "SFX Volume",
            Self::WindowMode => "Window Mode",
            Self::WindowResolution => "Resolution",
        }
    }
}

/// Condition controlling an authored menu element's enabled state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuEnabledWhen {
    /// Enabled whenever the authored element is enabled.
    #[default]
    Always,
    /// Enabled only while a committed latest save exists.
    HasLatestSave,
}

impl MenuEnabledWhen {
    /// Returns the label displayed in the menu editor.
    pub fn ui_label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::HasLatestSave => "Latest Save Exists",
        }
    }
}

/// Menu element variants with positional data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuElement {
    pub name: String,
    pub kind: MenuElementKind,
    pub rect: Rect,
    pub enabled: bool,
    #[serde(default)]
    pub enabled_when: MenuEnabledWhen,
    /// Runtime preference linked to this element, when present.
    #[serde(default)]
    pub setting_binding: Option<RuntimeSettingBinding>,
    pub visible: bool,
    pub z_order: i32,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub style_id: Option<String>,
}

impl MenuElement {
    /// Creates a new menu element.
    pub fn new(kind: MenuElementKind, rect: Rect) -> Self {
        Self {
            name: String::new(),
            kind,
            rect,
            enabled: true,
            enabled_when: MenuEnabledWhen::Always,
            setting_binding: None,
            visible: true,
            z_order: 0,
            class: None,
            style_id: None,
        }
    }

    /// Creates a label element.
    pub fn label(text_key: String, rect: Rect) -> Self {
        Self::new(
            MenuElementKind::Label(LabelElement {
                text_key,
                ..Default::default()
            }),
            rect,
        )
    }

    /// Creates a button element.
    pub fn button(text_key: String, action: MenuAction, rect: Rect) -> Self {
        Self::new(
            MenuElementKind::Button(ButtonElement {
                text_key,
                action,
                ..Default::default()
            }),
            rect,
        )
    }

    /// Creates a panel element.
    pub fn panel(rect: Rect) -> Self {
        Self::new(MenuElementKind::Panel(PanelElement), rect)
    }

    /// Creates a layout group element.
    pub fn layout_group(group: LayoutGroupElement, rect: Rect) -> Self {
        Self::new(MenuElementKind::LayoutGroup(group), rect)
    }

    /// Creates a dropdown that emits the selected option under the given event key.
    pub fn dropdown(
        key: String,
        options: Vec<DropdownOption>,
        default_value: String,
        rect: Rect,
    ) -> Self {
        Self::new(
            MenuElementKind::Dropdown(DropdownElement {
                key,
                options,
                default_value,
                ..Default::default()
            }),
            rect,
        )
    }

    /// Creates a slider element for adjusting a bounded numeric setting.
    pub fn slider(
        text_key: String,
        key: String,
        min: f32,
        max: f32,
        step: f32,
        default_value: f32,
        rect: Rect,
    ) -> Self {
        Self::new(
            MenuElementKind::Slider(SliderElement {
                text_key,
                key,
                min,
                max,
                step,
                default_value,
                ..Default::default()
            }),
            rect,
        )
    }
}
