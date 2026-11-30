-- Auto-generated. Do not edit.
-- bishop-owner: shared-engine
---@meta
---@alias vec2 { x: number, y: number }
---@alias vec3 { x: number, y: number, z: number }

---@alias LightingLayerScope "owning_layer"|"all_visible_layers"
---@alias LightStyle "smooth"|"pixel"

---@class LightSettings
---@field color number[]
---@field intensity number
---@field layer_scope LightingLayerScope
---@field style LightStyle
---@field pixel_size integer

---@class ShadowSettings
---@field softness number

---@class Active
---@field active boolean
---@field pin_count number

---@class Animation
---@field clips table
---@field variant table
---@field current table
---@field states table
---@field sprite_cache table
---@field flip_x boolean
---@field speed_multiplier number

---@class AreaLight
---@field offset vec2
---@field width number
---@field height number
---@field rotation_degrees number
---@field range number
---@field attenuation number
---@field settings LightSettings
---@field shadow ShadowSettings

---@class AudioSource
---@field groups table
---@field current table
---@field runtime_volume number

---@class Children
---@field entities table

---@class Collider
---@field shape table
---@field offset vec2
---@field animation table

---@class Cover
---@field hide boolean
---@field fade_alpha number

---@class CurrentFrame
---@field clip_id number
---@field col number
---@field row number
---@field offset vec2
---@field sprite_id number
---@field frame_size vec2
---@field flip_x boolean

---@class Damage
---@field amount number

---@class DirectionalLight
---@field direction vec2
---@field range number
---@field attenuation number
---@field inner_angle_degrees number
---@field outer_angle_degrees number
---@field settings LightSettings
---@field shadow ShadowSettings

---@alias FacingDirection Direction

--- Marker component
---@class Global

---@class Glow
---@field settings LightSettings
---@field halo_spread number

---@alias GravityScale number

---@alias Grounded boolean

---@class Interactable
---@field use_rect boolean
---@field offset vec2
---@field radius number
---@field rect_size vec2

---@class Kinematic
---@field contact_behavior table
---@field motion table
---@field runtime_origin_x number
---@field runtime_origin_y number
---@field runtime_has_origin boolean
---@field runtime_direction table
---@field runtime_enabled boolean
---@field runtime_running boolean

---@class LayerDoor
---@field usable boolean
---@field alpha number

---@alias Name string

---@class Occluder
---@field source table
---@field layer_scope table

---@alias Parent Entity

---@class ParticleEmitter
---@field config table

--- Marker component
---@class PhysicsBody

--- Marker component
---@class Player

--- Marker component
---@class PlayerProxy

---@class PointLight
---@field offset vec2
---@field settings LightSettings
---@field shadow ShadowSettings
---@field radius number
---@field attenuation number

---@class RoomCamera
---@field zoom vec2
---@field room_id number
---@field zoom_mode table
---@field camera_mode table

---@class Script
---@field script_id number
---@field data table

--- Marker component
---@class Sensor

---@alias Solid boolean

---@class SpeechBubble
---@field text string
---@field timer number
---@field color table
---@field offset table
---@field font_size table
---@field max_width table
---@field show_background boolean
---@field background_color table

---@class SpotLight
---@field offset vec2
---@field direction vec2
---@field range number
---@field attenuation number
---@field inner_angle_degrees number
---@field outer_angle_degrees number
---@field settings LightSettings
---@field shadow ShadowSettings

---@class Sprite
---@field sprite number

---@class SubPixel
---@field x number
---@field y number

---@class TilePlacement
---@field definition number
---@field grid_x number
---@field grid_y number

---@class Transform
---@field visible boolean
---@field position vec2
---@field pivot table
---@field z number

---@class Velocity
---@field x number
---@field y number

---@alias Walkable boolean

---@class WorldEntry
---@field name string
---@field is_start boolean

---@class WorldExit
---@field destination table
---@field entry table
---@field trigger table

---@class ComponentId
---@field Active "Active"
---@field Animation "Animation"
---@field AreaLight "AreaLight"
---@field AudioSource "AudioSource"
---@field Children "Children"
---@field Collider "Collider"
---@field Cover "Cover"
---@field CurrentFrame "CurrentFrame"
---@field Damage "Damage"
---@field DirectionalLight "DirectionalLight"
---@field FacingDirection "FacingDirection"
---@field Global "Global"
---@field Glow "Glow"
---@field GravityScale "GravityScale"
---@field Grounded "Grounded"
---@field Interactable "Interactable"
---@field Kinematic "Kinematic"
---@field LayerDoor "LayerDoor"
---@field Name "Name"
---@field Occluder "Occluder"
---@field Parent "Parent"
---@field ParticleEmitter "ParticleEmitter"
---@field PhysicsBody "PhysicsBody"
---@field Player "Player"
---@field PlayerProxy "PlayerProxy"
---@field PointLight "PointLight"
---@field RoomCamera "RoomCamera"
---@field Script "Script"
---@field Sensor "Sensor"
---@field Solid "Solid"
---@field SpeechBubble "SpeechBubble"
---@field SpotLight "SpotLight"
---@field Sprite "Sprite"
---@field SubPixel "SubPixel"
---@field TilePlacement "TilePlacement"
---@field Transform "Transform"
---@field Velocity "Velocity"
---@field Walkable "Walkable"
---@field WorldEntry "WorldEntry"
---@field WorldExit "WorldExit"

local C = {}

C.Active = "Active"
C.Animation = "Animation"
C.AreaLight = "AreaLight"
C.AudioSource = "AudioSource"
C.Children = "Children"
C.Collider = "Collider"
C.Cover = "Cover"
C.CurrentFrame = "CurrentFrame"
C.Damage = "Damage"
C.DirectionalLight = "DirectionalLight"
C.FacingDirection = "FacingDirection"
C.Global = "Global"
C.Glow = "Glow"
C.GravityScale = "GravityScale"
C.Grounded = "Grounded"
C.Interactable = "Interactable"
C.Kinematic = "Kinematic"
C.LayerDoor = "LayerDoor"
C.Name = "Name"
C.Occluder = "Occluder"
C.Parent = "Parent"
C.ParticleEmitter = "ParticleEmitter"
C.PhysicsBody = "PhysicsBody"
C.Player = "Player"
C.PlayerProxy = "PlayerProxy"
C.PointLight = "PointLight"
C.RoomCamera = "RoomCamera"
C.Script = "Script"
C.Sensor = "Sensor"
C.Solid = "Solid"
C.SpeechBubble = "SpeechBubble"
C.SpotLight = "SpotLight"
C.Sprite = "Sprite"
C.SubPixel = "SubPixel"
C.TilePlacement = "TilePlacement"
C.Transform = "Transform"
C.Velocity = "Velocity"
C.Walkable = "Walkable"
C.WorldEntry = "WorldEntry"
C.WorldExit = "WorldExit"

return C
