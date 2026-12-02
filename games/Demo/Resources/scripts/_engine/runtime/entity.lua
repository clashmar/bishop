-- Auto-generated. Do not edit.
-- bishop-owner: shared-engine
---@meta

---@class Entity
---@field id integer
local Entity = {}

---@return nil
function Entity:despawn() end

-- Component getters
---@overload fun(self: Entity, component: "Active"): Active
---@overload fun(self: Entity, component: "Animation"): Animation
---@overload fun(self: Entity, component: "AreaLight"): AreaLight
---@overload fun(self: Entity, component: "AudioSource"): AudioSource
---@overload fun(self: Entity, component: "Children"): Children
---@overload fun(self: Entity, component: "Collider"): Collider
---@overload fun(self: Entity, component: "Cover"): Cover
---@overload fun(self: Entity, component: "CurrentFrame"): CurrentFrame
---@overload fun(self: Entity, component: "Damage"): Damage
---@overload fun(self: Entity, component: "FacingDirection"): FacingDirection
---@overload fun(self: Entity, component: "Global"): Global
---@overload fun(self: Entity, component: "Glow"): Glow
---@overload fun(self: Entity, component: "GravityScale"): GravityScale
---@overload fun(self: Entity, component: "Grounded"): Grounded
---@overload fun(self: Entity, component: "Interactable"): Interactable
---@overload fun(self: Entity, component: "Kinematic"): Kinematic
---@overload fun(self: Entity, component: "LayerDoor"): LayerDoor
---@overload fun(self: Entity, component: "Name"): Name
---@overload fun(self: Entity, component: "Occluder"): Occluder
---@overload fun(self: Entity, component: "Parent"): Parent
---@overload fun(self: Entity, component: "ParticleEmitter"): ParticleEmitter
---@overload fun(self: Entity, component: "PhysicsBody"): PhysicsBody
---@overload fun(self: Entity, component: "Player"): Player
---@overload fun(self: Entity, component: "PlayerProxy"): PlayerProxy
---@overload fun(self: Entity, component: "PointLight"): PointLight
---@overload fun(self: Entity, component: "RoomCamera"): RoomCamera
---@overload fun(self: Entity, component: "Script"): Script
---@overload fun(self: Entity, component: "Sensor"): Sensor
---@overload fun(self: Entity, component: "Solid"): Solid
---@overload fun(self: Entity, component: "SpeechBubble"): SpeechBubble
---@overload fun(self: Entity, component: "SpotLight"): SpotLight
---@overload fun(self: Entity, component: "Sprite"): Sprite
---@overload fun(self: Entity, component: "SubPixel"): SubPixel
---@overload fun(self: Entity, component: "TilePlacement"): TilePlacement
---@overload fun(self: Entity, component: "Transform"): Transform
---@overload fun(self: Entity, component: "Velocity"): Velocity
---@overload fun(self: Entity, component: "Walkable"): Walkable
---@overload fun(self: Entity, component: "WorldEntry"): WorldEntry
---@overload fun(self: Entity, component: "WorldExit"): WorldExit
---@param component ComponentId
---@return table|nil
function Entity:get(component) end

-- Generic set method
---@param component ComponentId
---@param value any
function Entity:set(component, value) end

-- Typed component setters
---@param self Entity
---@param v Active
function Entity:set_active(v) end

---@param self Entity
---@param v Animation
function Entity:set_animation(v) end

---@param self Entity
---@param v AreaLight
function Entity:set_area_light(v) end

---@param self Entity
---@param v AudioSource
function Entity:set_audio_source(v) end

---@param self Entity
---@param v Children
function Entity:set_children(v) end

---@param self Entity
---@param v Collider
function Entity:set_collider(v) end

---@param self Entity
---@param v Cover
function Entity:set_cover(v) end

---@param self Entity
---@param v CurrentFrame
function Entity:set_current_frame(v) end

---@param self Entity
---@param v Damage
function Entity:set_damage(v) end

---@param self Entity
---@param v FacingDirection
function Entity:set_facing_direction(v) end

---@param self Entity
---@param v Global
function Entity:set_global(v) end

---@param self Entity
---@param v Glow
function Entity:set_glow(v) end

---@param self Entity
---@param v GravityScale
function Entity:set_gravity_scale(v) end

---@param self Entity
---@param v Grounded
function Entity:set_grounded(v) end

---@param self Entity
---@param v Interactable
function Entity:set_interactable(v) end

---@param self Entity
---@param v Kinematic
function Entity:set_kinematic(v) end

---@param self Entity
---@param v LayerDoor
function Entity:set_layer_door(v) end

---@param self Entity
---@param v Name
function Entity:set_name(v) end

---@param self Entity
---@param v Occluder
function Entity:set_occluder(v) end

---@param self Entity
---@param v Parent
function Entity:set_parent(v) end

---@param self Entity
---@param v ParticleEmitter
function Entity:set_particle_emitter(v) end

---@param self Entity
---@param v PhysicsBody
function Entity:set_physics_body(v) end

---@param self Entity
---@param v Player
function Entity:set_player(v) end

---@param self Entity
---@param v PlayerProxy
function Entity:set_player_proxy(v) end

---@param self Entity
---@param v PointLight
function Entity:set_point_light(v) end

---@param self Entity
---@param v RoomCamera
function Entity:set_room_camera(v) end

---@param self Entity
---@param v Script
function Entity:set_script(v) end

---@param self Entity
---@param v Sensor
function Entity:set_sensor(v) end

---@param self Entity
---@param v Solid
function Entity:set_solid(v) end

---@param self Entity
---@param v SpeechBubble
function Entity:set_speech_bubble(v) end

---@param self Entity
---@param v SpotLight
function Entity:set_spot_light(v) end

---@param self Entity
---@param v Sprite
function Entity:set_sprite(v) end

---@param self Entity
---@param v SubPixel
function Entity:set_sub_pixel(v) end

---@param self Entity
---@param v TilePlacement
function Entity:set_tile_placement(v) end

---@param self Entity
---@param v Transform
function Entity:set_transform(v) end

---@param self Entity
---@param v Velocity
function Entity:set_velocity(v) end

---@param self Entity
---@param v Walkable
function Entity:set_walkable(v) end

---@param self Entity
---@param v WorldEntry
function Entity:set_world_entry(v) end

---@param self Entity
---@param v WorldExit
function Entity:set_world_exit(v) end

---@param component ComponentId
---@return boolean
function Entity:has(component) end

---@param ... ComponentId
---@return boolean
function Entity:has_any(...) end

---@param ... ComponentId
---@return boolean
function Entity:has_all(...) end

---@vararg any Arguments passed to the entity's interact function
---@return nil
function Entity:interact(...) end

---@return { enabled: boolean, running: boolean, mode: string, axis: string, direction: string, speed: number, travel_distance: number }
function Entity:get_kinematic_state() end

---@return nil
function Entity:start_kinematic() end

---@return nil
function Entity:stop_kinematic() end

---@return nil
function Entity:reverse_kinematic() end

---@param enabled boolean
---@return nil
function Entity:set_kinematic_enabled(enabled) end

---@param mode 'none'|'constant'|'ping_pong'
---@return nil
function Entity:set_kinematic_mode(mode) end

---@param axis 'horizontal'|'vertical'
---@return nil
function Entity:set_kinematic_axis(axis) end

---@param direction 'positive'|'negative'
---@return nil
function Entity:set_kinematic_direction(direction) end

---@param speed number
---@return nil
function Entity:set_kinematic_speed(speed) end

---@param distance number
---@return nil
function Entity:set_kinematic_travel_distance(distance) end

---@return boolean
function Entity:is_kinematic_running() end

---@return Entity|nil
function Entity:find_best_interactable() end

--- Sets the active animation clip.
---@param clip_name string The name of the clip (e.g. "Walk", "Idle")
function Entity:set_clip(clip_name) end

--- Gets the current animation clip name.
---@return string|nil
function Entity:get_clip() end

--- Resets the current clip to frame 0.
function Entity:reset_clip() end

--- Sets horizontal flip for the sprite.
---@param flip_x boolean Whether to flip horizontally
function Entity:set_flip_x(flip_x) end

--- Gets the horizontal flip state.
---@return boolean
function Entity:get_flip_x() end

--- Sets the facing direction (for auto-flip with mirrored clips).
---@param direction Direction|string
function Entity:set_facing(direction) end

--- Sets the animation playback speed multiplier.
---@param speed number Speed multiplier (1.0 = normal)
function Entity:set_anim_speed(speed) end

--- Instantly moves the entity to an absolute world position.
---@param position vec2
function Entity:teleport(position) end

--- Instantly offsets the entity by a world-space delta.
---@param delta vec2
function Entity:move_by(delta) end

--- Moves this entity to a generated entry handle destination.
---@param entry table
---@return nil
function Entity:move_to_entry(entry) end

--- Moves this entity between the Front and Back layers in its current room.
---@param layer string
---@return nil
function Entity:move_to_layer(layer) end

--- Moves this entity to the target room.
---@param room_id integer
---@return nil
function Entity:move_to_room(room_id) end

--- Moves this entity to another world.
--- Arrives at the named entry point, or the world's start when omitted.
---@param world_name string
---@param entry_name string|nil
---@return nil
function Entity:move_to_world(world_name, entry_name) end

--- Executes this entity's WorldExit component (transport the player or activate a world).
---@return nil
function Entity:trigger_world_exit() end

--- Removes this entity from its current room membership.
function Entity:remove_from_room() end

--- Returns the authored room layer this entity belongs to.
---@return string|nil
function Entity:current_layer() end

--- Returns the room this entity belongs to.
---@return integer|nil
function Entity:current_room() end

--- Returns this entity's parent.
---@return Entity|nil
function Entity:parent() end

--- Returns this entity's children.
---@return Entity[]
function Entity:children() end

--- Returns this entity's hierarchy root.
---@return Entity
function Entity:root() end

--- Gets the current animation frame indices.
---@return {col: integer, row: integer}|nil
function Entity:get_current_frame() end

--- Checks if the current non-looping clip has finished.
---@return boolean
function Entity:is_clip_finished() end

--- Shows a speech bubble with text from a dialogue file.
---@param dialogue_id TomlId
---@param key string The dialogue key (e.g. "greeting")
---@param opts? {vars?: table<string, string>, duration?: number, color?: number[], offset?: number[], font_size?: number, max_width?: number, show_background?: boolean, background_color?: number[]}
function Entity:say(dialogue_id, key, opts) end

--- Removes any speech bubble from the entity.
function Entity:clear_speech() end

--- Checks if the entity currently has a speech bubble.
---@return boolean
function Entity:is_speaking() end

--- Plays the named sound group configured on this entity's AudioSource component.
--- If the group is looping, starts a loop owned by this entity.
--- If one-shot, plays with the group's pitch and volume variation.
---@param group_name SoundGroupId
function Entity:play_sound(group_name) end

--- Replaces this entity's particle emitter settings.
---@param config ParticleEmitterConfig
---@return nil
function Entity:configure_particles(config) end

--- Emits a burst when this entity uses burst mode.
---@return nil
function Entity:burst_particles() end

--- Starts continuous emission when this entity uses continuous mode.
---@return nil
function Entity:start_particles() end

--- Stops continuous emission without removing live particles.
---@return nil
function Entity:stop_particles() end

--- Stops a looping sound started by this entity's AudioSource.
--- Accepts an optional table with 'immediate' (bool) or 'fade_out' (number) overrides.
--- When called without options, uses the authored stop behavior from the AudioSource.
function Entity:stop_sound(opts) end

--- Sets a runtime gain multiplier on this entity's AudioSource groups (0.0–1.0).
--- Takes effect on the next play_sound() call.
---@param v number Volume in range 0.0–1.0
function Entity:set_sound_volume(v) end

return Entity
