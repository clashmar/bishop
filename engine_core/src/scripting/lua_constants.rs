/// Generated Lua filenames.
pub mod lua_files {
    pub const LUARC: &str = ".luarc.json";
    pub const LUACHECK: &str = ".luacheckrc";
    pub const STYLUA: &str = "stylua.toml";
    pub const MAIN: &str = "main.lua";
    pub const ENGINE: &str = "engine.lua";
    pub const COMPONENTS: &str = "components.lua";
    pub const ENTITY: &str = "entity.lua";
    pub const SPATIAL: &str = "spatial.lua";
    pub const GRID: &str = "grid.lua";
    pub const INPUT: &str = "input.lua";
    pub const INPUT_ACTIONS: &str = "input_actions.lua";
    pub const DIRECTION: &str = "direction.lua";
    pub const SCRIPT: &str = "script.lua";
    pub const GLOBALS: &str = "globals.lua";
    pub const ANIMATIONS: &str = "animations.lua";
    pub const SOUNDS: &str = "sounds.lua";
    pub const PREFABS: &str = "prefabs.lua";
    pub const TEXT: &str = "text.lua";
    pub const MENU: &str = "menu.lua";
    pub const SETTINGS: &str = "settings.lua";
    pub const MENUS: &str = "menus.lua";
    pub const WORLDS: &str = "worlds.lua";
    pub const ENTRIES: &str = "entries.lua";
    pub const AUDIO: &str = "audio.lua";
    pub const SAVE: &str = "save.lua";
    pub const THEME: &str = "theme.lua";
    pub const COLOR: &str = "color.lua";
    pub const EVENT_TAGS: &str = "event_tags.lua";
    pub const BISHOP_THEME: &str = "bishop_theme.lua";
}

/// Ownership markers for generated Lua files.
pub mod lua_ownership {
    pub const LUA_OWNER_SHARED_ENGINE: &str = "-- bishop-owner: shared-engine";
    pub const LUA_OWNER_GAME_GENERATED: &str = "-- bishop-owner: game-generated";
}

/// Global Lua names.
pub mod lua_globals {
    pub const LUA_GAME_CTX: &str = "lua_game_ctx";
    pub const LUA_EVENT_BUS: &str = "lua_event_bus";
    pub const ENTITY_HANDLE: &str = "entity";
    pub const ENGINE: &str = "engine";
    pub const COLOR: &str = "Color";
    pub const WIDGET: &str = "Widget";
    pub const PRIVATE: &str = "private";
    pub const LOCAL: &str = "local";
    pub const INPUT: &str = "Input";
    pub const INPUT_ACTION: &str = "InputAction";
    pub const DIRECTION: &str = "Direction";
    pub const COMPONENTS: &str = "Components";
    pub const ANIMATIONS: &str = "Animations";
    pub const PREFABS: &str = "Prefabs";
    pub const SOUNDS: &str = "Sounds";
    pub const MENUS: &str = "Menus";
    pub const WORLDS: &str = "Worlds";
    pub const ENTRIES: &str = "Entries";
    pub const EVENT_TAGS: &str = "EventTags";
    pub const SCRIPT: &str = "Script";
    pub const ENTITY: &str = "Entity";
}

/// Lua script directories.
pub mod lua_dirs {
    pub const ENGINE: &str = "_engine";
    pub const SCRIPTS: &str = "scripts";
    pub const DATA: &str = "data";
    pub const RUNTIME: &str = "runtime";
    pub const UI: &str = "ui";
}

/// Shared Lua field names.
pub mod lua_fields {
    pub const ID: &str = "id";
    pub const NAME: &str = "name";
    pub const PUBLIC: &str = "public";
    pub const POSITION: &str = "position";
    pub const WORLD_ID: &str = "world_id";
    pub const ROOM_ID: &str = "room_id";
    pub const X: &str = "x";
    pub const Y: &str = "y";
    pub const Z: &str = "z";
}

/// Built-in tag constants.
pub mod lua_event_tag {
    pub const TAG_FILE: &str = "event_tags.lua";
    pub const AUTOSAVE: &str = "Autosave";
    pub const CUSTOM: &str = "Custom";
    pub const TAGS: &str = "tags";
}

/// Lua names for querying game-defined input actions.
pub mod lua_input {
    pub const IS_ACTION_DOWN: &str = "is_action_down";
    pub const IS_ACTION_PRESSED: &str = "is_action_pressed";
    pub const IS_ACTION_RELEASED: &str = "is_action_released";
}

/// Root engine Lua table names.
pub mod lua_engine {
    pub const ENGINE: &str = "engine";
    pub const ASSET: &str = "asset";
    pub const GLOBAL: &str = "global";
    pub const CALL: &str = "call";
    pub const ON: &str = "on";
    pub const EMIT: &str = "emit";
    pub const INPUT: &str = "input";
    pub const LOG: &str = "log";
    pub const PREFAB: &str = "prefab";
    pub const SPATIAL: &str = "spatial";
    pub const GRID: &str = "grid";
    pub const GET_TRANSFORM: &str = "get_transform";
    pub const SPAWN: &str = "spawn";
    pub const TOML: &str = "toml";
    pub const THEME: &str = "theme";
    pub const QUIT_TO_TITLE: &str = "quit_to_title";
    pub const OVERLAY_WORLD: &str = "overlay_world";
    pub const OVERLAY_ENTRY: &str = "overlay_entry";
    pub const RETURN_FROM_WORLD: &str = "return_from_world";
    pub const RESTORE_LOCATION: &str = "restore_location";
    pub const CURRENT_WORLD: &str = "current_world";
}

/// Grid Lua method and field names.
pub mod lua_grid {
    pub const CELL_AT: &str = "cell_at";
    pub const CELL_FOR_ENTITY: &str = "cell_for_entity";
    pub const IS_BLOCKED: &str = "is_blocked";
    pub const NEIGHBORS: &str = "neighbors";
    pub const CAN_STEP: &str = "can_step";
    pub const NEXT_STEP_TOWARDS: &str = "next_step_towards";
    pub const FIND_PATH: &str = "find_path";
    pub const ACTOR: &str = "actor";
    pub const FROM: &str = "from";
    pub const TO: &str = "to";
    pub const MAX_STEPS: &str = "max_steps";
    pub const X: &str = "x";
    pub const Y: &str = "y";
    pub const STATUS: &str = "status";
    pub const PATH: &str = "path";
    pub const REASON: &str = "reason";
    pub const OK: &str = "ok";
    pub const BLOCKED: &str = "blocked";
    pub const NO_PATH: &str = "no_path";
    pub const BUDGET_EXHAUSTED: &str = "budget_exhausted";
    pub const INVALID_ENDPOINT: &str = "invalid_endpoint";
}

/// Spatial Lua method and field names.
pub mod lua_spatial {
    pub const RAYCAST: &str = "raycast";
    pub const HAS_LINE_OF_SIGHT: &str = "has_line_of_sight";
    pub const FROM: &str = "from";
    pub const TO: &str = "to";
    pub const IGNORE: &str = "ignore";
    pub const HIT: &str = "hit";
    pub const ENTITY: &str = "entity";
    pub const POINT: &str = "point";
    pub const NORMAL: &str = "normal";
    pub const DISTANCE: &str = "distance";
}

/// Entity Lua method names.
pub mod lua_entity {
    pub const UPDATE: &str = "update";
    pub const INIT: &str = "init";
    pub const DESPAWN: &str = "despawn";
    pub const GET: &str = "get";
    pub const SET: &str = "set";
    pub const HAS: &str = "has";
    pub const HAS_ANY: &str = "has_any";
    pub const HAS_ALL: &str = "has_all";
    pub const INTERACT: &str = "interact";
    pub const FIND_BEST_INTERACTABLE: &str = "find_best_interactable";
    pub const TELEPORT: &str = "teleport";
    pub const MOVE_BY: &str = "move_by";
    pub const MOVE_TO_ROOM: &str = "move_to_room";
    pub const MOVE_TO_WORLD: &str = "move_to_world";
    pub const MOVE_TO_ENTRY: &str = "move_to_entry";
    pub const MOVE_TO_LAYER: &str = "move_to_layer";
    pub const TRIGGER_WORLD_EXIT: &str = "trigger_world_exit";
    pub const REMOVE_FROM_ROOM: &str = "remove_from_room";
    pub const CURRENT_ROOM: &str = "current_room";
    pub const CURRENT_LAYER: &str = "current_layer";
    pub const PARENT: &str = "parent";
    pub const CHILDREN: &str = "children";
    pub const ROOT: &str = "root";
    pub const START_KINEMATIC: &str = "start_kinematic";
    pub const STOP_KINEMATIC: &str = "stop_kinematic";
    pub const REVERSE_KINEMATIC: &str = "reverse_kinematic";
    pub const SET_KINEMATIC_ENABLED: &str = "set_kinematic_enabled";
    pub const SET_KINEMATIC_MODE: &str = "set_kinematic_mode";
    pub const SET_KINEMATIC_AXIS: &str = "set_kinematic_axis";
    pub const SET_KINEMATIC_DIRECTION: &str = "set_kinematic_direction";
    pub const SET_KINEMATIC_SPEED: &str = "set_kinematic_speed";
    pub const SET_KINEMATIC_TRAVEL_DISTANCE: &str = "set_kinematic_travel_distance";
    pub const IS_KINEMATIC_RUNNING: &str = "is_kinematic_running";
    pub const GET_KINEMATIC_STATE: &str = "get_kinematic_state";
}

/// Particle emitter Lua names and enum representations.
pub mod lua_particles {
    pub const MODULE: &str = "particles";
    pub const CREATE: &str = "create";
    pub const ENTITY_CONFIGURE: &str = "configure_particles";
    pub const ENTITY_BURST: &str = "burst_particles";
    pub const ENTITY_START: &str = "start_particles";
    pub const ENTITY_STOP: &str = "stop_particles";
    pub const POSITION: &str = "position";
    pub const CONFIG: &str = "config";
    pub const MODE: &str = "mode";
    pub const MODE_BURST: &str = "burst";
    pub const MODE_CONTINUOUS: &str = "continuous";
    pub const VISUAL: &str = "visual";
    pub const VISUAL_PIXEL: &str = "pixel";
    pub const VISUAL_LINE: &str = "line";
    pub const VISUAL_SPRITE: &str = "sprite";
    pub const AREA_SIZE: &str = "area_size";
    pub const LINE_LENGTH: &str = "line_length";
    pub const LIFETIME_MIN: &str = "lifetime_min";
    pub const LIFETIME_MAX: &str = "lifetime_max";
    pub const VELOCITY_MIN: &str = "velocity_min";
    pub const VELOCITY_MAX: &str = "velocity_max";
    pub const SCALE_START: &str = "scale_start";
    pub const SCALE_END: &str = "scale_end";
    pub const COLOR: &str = "color";
    pub const OPACITY_START: &str = "opacity_start";
    pub const OPACITY_END: &str = "opacity_end";
    pub const BURST_COUNT: &str = "burst_count";
    pub const EMISSION_RATE: &str = "emission_rate";
    pub const MAX_PARTICLES: &str = "max_particles";
    pub const SEED: &str = "seed";
    pub const FRAME: &str = "frame";
    pub const CLIP_ID: &str = "clip_id";
    pub const COL: &str = "col";
    pub const ROW: &str = "row";
    pub const OFFSET: &str = "offset";
    pub const SPRITE_ID: &str = "sprite_id";
    pub const FRAME_SIZE: &str = "frame_size";
    pub const FLIP_X: &str = "flip_x";
    pub const CLASS_FRAME: &str = "ParticleFrame";
    pub const CLASS_SPRITE_VISUAL: &str = "ParticleSpriteVisual";
    pub const CLASS_SPRITE_VISUAL_DATA: &str = "ParticleSpriteVisualData";
    pub const CLASS_CONFIG: &str = "ParticleEmitterConfig";
}

/// Kinematic Lua constants.
pub mod lua_kinematic {
    pub const MODE_NONE: &str = "none";
    pub const MODE_CONSTANT: &str = "constant";
    pub const MODE_PING_PONG: &str = "ping_pong";
    pub const AXIS_HORIZONTAL: &str = "horizontal";
    pub const AXIS_VERTICAL: &str = "vertical";
    pub const DIRECTION_POSITIVE: &str = "positive";
    pub const DIRECTION_NEGATIVE: &str = "negative";
    pub const STATE_ENABLED: &str = "enabled";
    pub const STATE_RUNNING: &str = "running";
    pub const STATE_MODE: &str = "mode";
    pub const STATE_AXIS: &str = "axis";
    pub const STATE_DIRECTION: &str = "direction";
    pub const STATE_SPEED: &str = "speed";
    pub const STATE_TRAVEL_DISTANCE: &str = "travel_distance";
    pub const EVENT_KINEMATIC: &str = "kinematic";
    pub const EVENT_OTHER: &str = "other";
    pub const EVENT_SELF_ENTITY: &str = "self_entity";
    pub const EVENT_ROLE: &str = "role";
    pub const EVENT_KIND: &str = "kind";
    pub const CALLBACK_KINEMATIC_CONTACT: &str = "on_kinematic_contact";
    pub const ROLE_KINEMATIC: &str = "kinematic";
    pub const ROLE_OTHER: &str = "other";
    pub const KIND_TRIGGER: &str = "trigger";
}

/// Sensor Lua constants.
pub mod lua_sensor {
    pub const EVENT_SENSOR: &str = "sensor";
    pub const EVENT_BODY: &str = "body";
    pub const EVENT_OTHER: &str = "other";
    pub const EVENT_SELF_ENTITY: &str = "self_entity";
    pub const EVENT_ROLE: &str = "role";
    pub const EVENT_KIND: &str = "kind";
    pub const CALLBACK_SENSOR_ENTER: &str = "on_sensor_enter";
    pub const CALLBACK_SENSOR_STAY: &str = "on_sensor_stay";
    pub const CALLBACK_SENSOR_EXIT: &str = "on_sensor_exit";
    pub const ROLE_SENSOR: &str = "sensor";
    pub const ROLE_BODY: &str = "body";
    pub const KIND_ENTER: &str = "enter";
    pub const KIND_STAY: &str = "stay";
    pub const KIND_EXIT: &str = "exit";
}

/// Collision Lua constants.
pub mod lua_collision {
    pub const EVENT_FIRST: &str = "first";
    pub const EVENT_SECOND: &str = "second";
    pub const EVENT_KINEMATIC: &str = "kinematic";
    pub const EVENT_DYNAMIC: &str = "dynamic";
    pub const EVENT_OTHER: &str = "other";
    pub const EVENT_SELF_ENTITY: &str = "self_entity";
    pub const EVENT_ROLE: &str = "role";
    pub const EVENT_KIND: &str = "kind";
    pub const CALLBACK_COLLISION_ENTER: &str = "on_collision_enter";
    pub const CALLBACK_COLLISION_EXIT: &str = "on_collision_exit";
    pub const CALLBACK_COLLISION_SQUEEZE: &str = "on_collision_squeeze";
    pub const ROLE_FIRST: &str = "first";
    pub const ROLE_SECOND: &str = "second";
    pub const ROLE_KINEMATIC: &str = "kinematic";
    pub const ROLE_DYNAMIC: &str = "dynamic";
    pub const KIND_ENTER: &str = "enter";
    pub const KIND_EXIT: &str = "exit";
    pub const KIND_SQUEEZE: &str = "squeeze";
}

/// Lua event names passed to `engine.on` / `engine.emit`.
pub mod lua_events {
    pub const EVENTS: &str = "events";
    pub const ROOM_ENTERED_FIELD: &str = "room_entered";
    pub const ROOM_ENTERED: &str = "room:entered";
    pub const WORLD_ENTERED_FIELD: &str = "world_entered";
    pub const WORLD_ENTERED: &str = "world:entered";
    pub const SAVE_SUCCEEDED_FIELD: &str = "save_succeeded";
    pub const SAVE_SUCCEEDED: &str = "save:succeeded";
    pub const SAVE_FAILED_FIELD: &str = "save_failed";
    pub const SAVE_FAILED: &str = "save:failed";
    pub const KINEMATIC_CONTACT: &str = "kinematic:contact";
    pub const COLLISION_ENTER_FIELD: &str = "collision_enter";
    pub const COLLISION_ENTER: &str = "collision:enter";
    pub const COLLISION_EXIT_FIELD: &str = "collision_exit";
    pub const COLLISION_EXIT: &str = "collision:exit";
    pub const COLLISION_SQUEEZE_FIELD: &str = "collision_squeeze";
    pub const COLLISION_SQUEEZE: &str = "collision:squeeze";
    pub const SENSOR_ENTER_FIELD: &str = "sensor_enter";
    pub const SENSOR_ENTER: &str = "sensor:enter";
    pub const SENSOR_STAY_FIELD: &str = "sensor_stay";
    pub const SENSOR_STAY: &str = "sensor:stay";
    pub const SENSOR_EXIT_FIELD: &str = "sensor_exit";
    pub const SENSOR_EXIT: &str = "sensor:exit";
}

/// Animation Lua method names.
pub mod lua_animation {
    pub const SET_CLIP: &str = "set_clip";
    pub const GET_CLIP: &str = "get_clip";
    pub const RESET_CLIP: &str = "reset_clip";
    pub const SET_FLIP_X: &str = "set_flip_x";
    pub const GET_FLIP_X: &str = "get_flip_x";
    pub const SET_FACING: &str = "set_facing";
    pub const SET_ANIM_SPEED: &str = "set_anim_speed";
    pub const GET_CURRENT_FRAME: &str = "get_current_frame";
    pub const IS_CLIP_FINISHED: &str = "is_clip_finished";
    pub const ON_CLIP_FINISHED: &str = "on_clip_finished";
}

/// Text Lua names.
pub mod lua_text {
    pub const SAY: &str = "say";
    pub const SAY_DIALOGUE: &str = "say_dialogue";
    pub const CLEAR_SPEECH: &str = "clear_speech";
    pub const IS_SPEAKING: &str = "is_speaking";
    pub const TEXT: &str = "text";
    pub const GET_LANGUAGE: &str = "get_language";
    pub const GET_LANGUAGES: &str = "get_languages";
    pub const SET_LANGUAGE: &str = "set_language";
    pub const GET_CONFIG: &str = "get_config";
}

/// Menu Lua names.
pub mod lua_menu {
    pub const MENU: &str = "menu";
    pub const OPEN: &str = "open";
    pub const CLOSE: &str = "close";
    pub const IS_OPEN: &str = "is_open";
    pub const SET_ENABLED: &str = "set_enabled";
    pub const SET_VISIBLE: &str = "set_visible";
    pub const SET_SLIDER_VALUE: &str = "set_slider_value";
    pub const SET_DROPDOWN_OPTIONS: &str = "set_dropdown_options";
    pub const SET_DROPDOWN_VALUE: &str = "set_dropdown_value";
    pub const DROPDOWN_OPTION_CLASS: &str = "MenuDropdownOption";
    pub const DROPDOWN_OPTION_VALUE: &str = "value";
    pub const DROPDOWN_OPTION_LABEL: &str = "label";
    pub const DROPDOWN_EVENT_PREFIX: &str = "dropdown:";
    pub const SLIDER_EVENT_PREFIX: &str = "slider:";
    pub const MENUS_CLASS: &str = "Menus";
}

/// Runtime settings Lua names and events.
pub mod lua_settings {
    pub const SETTINGS: &str = "settings";
    pub const GET_MASTER_VOLUME: &str = "get_master_volume";
    pub const SET_MASTER_VOLUME: &str = "set_master_volume";
    pub const GET_MUSIC_VOLUME: &str = "get_music_volume";
    pub const SET_MUSIC_VOLUME: &str = "set_music_volume";
    pub const GET_SFX_VOLUME: &str = "get_sfx_volume";
    pub const SET_SFX_VOLUME: &str = "set_sfx_volume";
    pub const GET_WINDOW_MODE: &str = "get_window_mode";
    pub const SET_WINDOW_MODE: &str = "set_window_mode";
    pub const GET_RESOLUTION: &str = "get_resolution";
    pub const SET_RESOLUTION: &str = "set_resolution";
    pub const GET_AVAILABLE_RESOLUTIONS: &str = "get_available_resolutions";
    pub const GET_AVAILABLE_WINDOW_MODES: &str = "get_available_window_modes";
    pub const WINDOW_MODE_OPTION_VALUE: &str = "value";
    pub const WINDOW_MODE_OPTION_LABEL: &str = "label";
    pub const RESOLUTION_WIDTH: &str = "width";
    pub const RESOLUTION_HEIGHT: &str = "height";
    pub const WINDOW_MODE_WINDOWED: &str = "windowed";
    pub const WINDOW_MODE_BORDERLESS: &str = "borderless_fullscreen";
    pub const WINDOW_MODE_EXCLUSIVE: &str = "exclusive_fullscreen";
}

/// Audio Lua names.
pub mod lua_audio {
    pub const AUDIO: &str = "audio";
    pub const PLAY_MUSIC: &str = "play_music";
    pub const IS_PLAYING: &str = "is_playing";
    pub const STOP_MUSIC: &str = "stop_music";
    pub const FADE_MUSIC: &str = "fade_music";
    pub const PLAY_SFX: &str = "play_sfx";
    pub const PRELOAD: &str = "preload";
    pub const SET_MASTER_VOLUME: &str = "set_master_volume";
    pub const SET_MUSIC_VOLUME: &str = "set_music_volume";
    pub const SET_SFX_VOLUME: &str = "set_sfx_volume";
    pub const UNLOAD: &str = "unload";
    pub const PLAY_RANDOM_SFX: &str = "play_random_sfx";
    pub const PLAY_SFX_VARIED: &str = "play_sfx_varied";
    pub const ENTITY_PLAY_SOUND: &str = "play_sound";
    pub const ENTITY_STOP_SOUND: &str = "stop_sound";
    pub const ENTITY_SET_SOUND_VOLUME: &str = "set_sound_volume";
    pub const STOP_IMMEDIATE: &str = "immediate";
    pub const STOP_FADE_OUT: &str = "fade_out";
}

/// Save Lua names.
pub mod lua_save {
    pub const SAVE: &str = "save";
    pub const REQUEST: &str = "request";
    pub const MANUAL: &str = "manual";
    pub const AUTO: &str = "auto";
    pub const CHECKPOINT: &str = "checkpoint";
    pub const LOAD_LATEST: &str = "load_latest";
    pub const REGISTER_PROVIDER: &str = "register_provider";
    pub const TO_STRING: &str = "to_string";
    pub const FROM_STRING: &str = "from_string";
    pub const HAS_LATEST: &str = "has_latest";
    pub const TRIGGERS: &str = "triggers";
    pub const LANE: &str = "lane";
    pub const TRIGGER: &str = "trigger";
    pub const PROVIDER_VERSION: &str = "version";
    pub const PROVIDER_CAPTURE: &str = "capture";
    pub const PROVIDER_APPLY: &str = "apply";
}

/// Theme Lua names.
pub mod lua_theme {
    pub const THEME: &str = "theme";
    pub const NEW: &str = "new";
    pub const ACTIVATE: &str = "activate";
    pub const RULE: &str = "rule";
    pub const CLASS_THEME: &str = "Theme";
    pub const CLASS_THEME_API: &str = "ThemeApi";
    pub const CLASS_COLOR: &str = "Color";
    pub const CLASS_WIDGET_TYPE: &str = "Widget";
    pub const SELECTOR: &str = "selector";
    pub const PROPS: &str = "props";
    pub const RULES_TABLE: &str = "_rules";
}

/// Color Lua names.
pub mod lua_color {
    pub const COLOR: &str = "Color";
    pub const FROM_HEX: &str = "from_hex";
    pub const RGBA: &str = "rgba";
    pub const R: &str = "r";
    pub const G: &str = "g";
    pub const B: &str = "b";
    pub const A: &str = "a";
}

/// Auto-generated documentation paths.
pub mod lua_docs {
    pub const DOCS_DIR: &str = "docs";
    pub const THEME_REFERENCE: &str = "THEME_REFERENCE.md";
}
