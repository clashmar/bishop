use crate::menu::menu_canvas::drawing::MenuCanvasFrame;
use crate::menu::menu_properties_panel::common_properties::row_visible;
use crate::menu::menu_properties_panel::{
    DropdownOptionWidgetIds, FIELD_HEIGHT, LABEL_WIDTH, ROW_HEIGHT,
};
use crate::menu::MenuEditor;
use bishop::prelude::*;
use engine_core::menu::{DropdownOption, MenuElement, MenuElementKind};
use widgets::{Button, Dropdown, TextInput, Widget, with_theme};

impl MenuEditor {
    pub(crate) fn draw_dropdown(
        &self,
        frame: &mut MenuCanvasFrame<'_>,
        element: &MenuElement,
        element_rect: Rect,
        is_selected: bool,
    ) {
        let MenuElementKind::Dropdown(dropdown) = &element.kind else {
            return;
        };
        let label = dropdown
            .options
            .iter()
            .find(|option| option.value == dropdown.default_value)
            .or_else(|| dropdown.options.first())
            .map_or("", |option| option.label.as_str());
        Dropdown::new(
            dropdown.widget_id,
            element_rect,
            label,
            &dropdown.options,
            |option| option.label.clone(),
        )
        .blocked(true)
        .show(frame.ctx);
        if !frame.preview {
            frame.ctx.draw_rectangle_lines(
                element_rect.x,
                element_rect.y,
                element_rect.w,
                element_rect.h,
                if is_selected { 2.0 } else { 1.0 },
                if is_selected {
                    with_theme(|theme| theme.highlight)
                } else {
                    Color::new(0.0, 0.0, 0.0, 0.0)
                },
            );
        }
    }

    pub(crate) fn draw_dropdown_properties(
        &mut self,
        ctx: &mut WgpuContext,
        y: &mut f32,
        x: f32,
        w: f32,
        blocked: bool,
        clip: &Rect,
    ) {
        let Some(element) = self.selected_element() else {
            return;
        };
        let MenuElementKind::Dropdown(dropdown) = &element.kind else {
            return;
        };
        let key = dropdown.key.clone();
        let default_value = dropdown.default_value.clone();
        let options = dropdown.options.clone();

        if self.properties_panel.widget_ids.dropdown_options.len() < options.len() {
            self.properties_panel.widget_ids.dropdown_options.resize_with(
                options.len(),
                DropdownOptionWidgetIds::default,
            );
        }

        if row_visible(*y, ROW_HEIGHT, clip) {
            ctx.draw_text("Event Key:", x, *y + 16.0, 12.0, Color::WHITE);
            let field_rect = Rect::new(x + LABEL_WIDTH, *y, w - LABEL_WIDTH, FIELD_HEIGHT);
            let (new_value, commit) = TextInput::new(
                self.properties_panel.widget_ids.dropdown_key_id,
                field_rect,
                &key,
            )
            .blocked(blocked)
            .show(ctx);
            self.push_input_update(commit, move |element| {
                if let MenuElementKind::Dropdown(dropdown) = &mut element.kind {
                    dropdown.key = new_value;
                }
            });
        }
        *y += ROW_HEIGHT;

        if row_visible(*y, ROW_HEIGHT, clip) {
            ctx.draw_text("Default:", x, *y + 16.0, 12.0, Color::WHITE);
            let field_rect = Rect::new(x + LABEL_WIDTH, *y, w - LABEL_WIDTH, FIELD_HEIGHT);
            let (new_value, commit) = TextInput::new(
                self.properties_panel.widget_ids.dropdown_default_id,
                field_rect,
                &default_value,
            )
            .blocked(blocked)
            .show(ctx);
            self.push_input_update(commit, move |element| {
                if let MenuElementKind::Dropdown(dropdown) = &mut element.kind {
                    dropdown.default_value = new_value;
                }
            });
        }
        *y += ROW_HEIGHT;

        ctx.draw_text("Options", x, *y + 16.0, 12.0, Color::GREY);
        *y += ROW_HEIGHT;
        for (index, option) in options.iter().enumerate() {
            let widget_ids = self.properties_panel.widget_ids.dropdown_options[index];
            if row_visible(*y, ROW_HEIGHT, clip) {
                ctx.draw_text("Value:", x, *y + 16.0, 12.0, Color::WHITE);
                let input_width = (w - LABEL_WIDTH - 36.0).max(0.0);
                let value_rect = Rect::new(x + LABEL_WIDTH, *y, input_width, FIELD_HEIGHT);
                let (value, commit) = TextInput::new(widget_ids.value, value_rect, &option.value)
                    .blocked(blocked)
                    .show(ctx);
                self.push_input_update(commit, move |element| {
                    if let MenuElementKind::Dropdown(dropdown) = &mut element.kind {
                        if let Some(option) = dropdown.options.get_mut(index) {
                            option.value = value;
                        }
                    }
                });
                let remove_rect = Rect::new(x + w - 32.0, *y, 32.0, FIELD_HEIGHT);
                if Button::new(remove_rect, "−").blocked(blocked).show(ctx) {
                    self.push_element_update(|element| {
                        if let MenuElementKind::Dropdown(dropdown) = &mut element.kind {
                            if index < dropdown.options.len() {
                                dropdown.options.remove(index);
                            }
                        }
                    });
                    self.properties_panel.widget_ids.dropdown_options.remove(index);
                }
            }
            *y += ROW_HEIGHT;

            if row_visible(*y, ROW_HEIGHT, clip) {
                ctx.draw_text("Label:", x, *y + 16.0, 12.0, Color::WHITE);
                let label_rect = Rect::new(x + LABEL_WIDTH, *y, w - LABEL_WIDTH, FIELD_HEIGHT);
                let (label, commit) = TextInput::new(widget_ids.label, label_rect, &option.label)
                    .blocked(blocked)
                    .show(ctx);
                self.push_input_update(commit, move |element| {
                    if let MenuElementKind::Dropdown(dropdown) = &mut element.kind {
                        if let Some(option) = dropdown.options.get_mut(index) {
                            option.label = label;
                        }
                    }
                });
            }
            *y += ROW_HEIGHT;
        }

        if row_visible(*y, ROW_HEIGHT, clip) {
            let button_rect = Rect::new(x + LABEL_WIDTH, *y, w - LABEL_WIDTH, FIELD_HEIGHT);
            if Button::new(button_rect, "Add Option")
                .blocked(blocked)
                .show(ctx)
            {
                self.push_element_update(|element| {
                    if let MenuElementKind::Dropdown(dropdown) = &mut element.kind {
                        dropdown.options.push(DropdownOption {
                            value: String::new(),
                            label: String::new(),
                        });
                    }
                });
                self.properties_panel
                    .widget_ids
                    .dropdown_options
                    .push(DropdownOptionWidgetIds::default());
            }
        }
        *y += ROW_HEIGHT;
    }
}
