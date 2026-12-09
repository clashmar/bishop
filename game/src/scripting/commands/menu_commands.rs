use crate::engine::Engine;
use crate::scripting::commands::lua_command::LuaCommand;
use engine_core::menu::DropdownOption;
use std::mem;

/// Command to open a menu by id.
pub struct OpenMenuCmd {
    pub menu_id: String,
}

impl LuaCommand for OpenMenuCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine.menu_manager.open_menu(&self.menu_id);
    }
}

/// Command to close the current menu.
pub struct CloseMenuCmd;

impl LuaCommand for CloseMenuCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine.menu_manager.close_menu();
    }
}

/// Command to set the enabled state of a named element in a menu template.
pub struct SetElementEnabledCmd {
    pub menu_id: String,
    pub element_name: String,
    pub enabled: bool,
}

impl LuaCommand for SetElementEnabledCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine
            .menu_manager
            .set_element_enabled(&self.menu_id, &self.element_name, self.enabled);
    }
}

/// Command to replace a dropdown's available options.
pub struct SetDropdownOptionsCmd {
    pub menu_id: String,
    pub element_name: String,
    pub options: Vec<DropdownOption>,
}

impl LuaCommand for SetDropdownOptionsCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine.menu_manager.set_dropdown_options(
            &self.menu_id,
            &self.element_name,
            mem::take(&mut self.options),
        );
    }
}

/// Command to initialize a dropdown value without dispatching a selection event.
pub struct SetDropdownValueCmd {
    pub key: String,
    pub value: String,
}

impl LuaCommand for SetDropdownValueCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine
            .menu_manager
            .set_dropdown_value(mem::take(&mut self.key), mem::take(&mut self.value));
    }
}

/// Command to initialize a slider value without dispatching a change event.
pub struct SetSliderValueCmd {
    pub key: String,
    pub value: f32,
}

impl LuaCommand for SetSliderValueCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine.menu_manager.set_slider_value(self.key.clone(), self.value);
    }
}

/// Command to set the visible state of a named element in a menu template.
pub struct SetElementVisibleCmd {
    pub menu_id: String,
    pub element_name: String,
    pub visible: bool,
}

impl LuaCommand for SetElementVisibleCmd {
    fn execute(&mut self, engine: &mut Engine) {
        engine
            .menu_manager
            .set_element_visible(&self.menu_id, &self.element_name, self.visible);
    }
}
