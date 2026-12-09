-- Auto-generated. Do not edit.
-- bishop-owner: shared-engine
---@meta

--- Runtime preferences shared by the current game.
engine.settings = {}
---@return number
function engine.settings.get_master_volume() end
---@return number
function engine.settings.get_music_volume() end
---@return number
function engine.settings.get_sfx_volume() end
---@return string
function engine.settings.get_window_mode() end
---@param value number
---@return nil
function engine.settings.set_master_volume(value) end
---@param value number
---@return nil
function engine.settings.set_music_volume(value) end
---@param value number
---@return nil
function engine.settings.set_sfx_volume(value) end
---@param value string
---@return nil
function engine.settings.set_window_mode(value) end
---@class RuntimeWindowModeOption
---@field value string
---@field label string
---@return RuntimeWindowModeOption[]
function engine.settings.get_available_window_modes() end
---@class DisplayResolution
---@field width integer
---@field height integer
---@return DisplayResolution[]
function engine.settings.get_available_resolutions() end
---@return integer width
---@return integer height
function engine.settings.get_resolution() end
---@param width integer
---@param height integer
---@return nil
function engine.settings.set_resolution(width, height) end
