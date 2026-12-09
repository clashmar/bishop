-- Auto-generated. Do not edit.
-- bishop-owner: shared-engine
---@meta

--- Menu system module
---@class MenuApi
engine.menu = {}

--- Opens a menu.
---@param menu string|Menus A menu id string or generated Menus table
---@return nil
function engine.menu.open(menu) end

--- Closes the current menu.
---@return nil
function engine.menu.close() end

--- Returns true if any menu is currently active.
---@return boolean
function engine.menu.is_open() end

--- Sets the enabled state of a named element in a menu template.
---@param menu string|Menus
---@param element_name string
---@param enabled boolean
---@return nil
function engine.menu.set_enabled(menu, element_name, enabled) end

--- Sets the visible state of a named element in a menu template.
---@param menu string|Menus
---@param element_name string
---@param visible boolean
---@return nil
function engine.menu.set_visible(menu, element_name, visible) end

--- Sets the initial value for a slider key without dispatching an event.
---@param key string
---@param value number
---@return nil
function engine.menu.set_slider_value(key, value) end

---@class MenuDropdownOption
---@field value string
---@field label string

--- Replaces the options for a named dropdown.
---@param menu string|Menus
---@param element_name string
---@param options MenuDropdownOption[]
---@return nil
function engine.menu.set_dropdown_options(menu, element_name, options) end

--- Sets a dropdown selection without dispatching an event.
---@param key string
---@param value string
---@return nil
function engine.menu.set_dropdown_value(key, value) end

