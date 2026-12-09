local GameManager = require("game_manager")
engine.game_manager = GameManager

require("save_manager")

-- Load and activate the game theme at startup
engine.theme.activate(require("bishop_theme"))

engine.on(engine.events.world_entered, function(id, name)
    engine.log.info("entered world: " .. name .. " (" .. id .. ")")
end)

engine.update = function(dt)
    if engine.input.is_action_pressed(InputAction.Pause) then
        engine.menu.open(Menus.Pause)
    end
end
