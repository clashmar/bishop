mod action_strip;
pub(crate) mod edit_mode;
mod aseprite_slice_import;
mod scrollable_pane;
mod shape_fields;
pub(crate) mod shadow_settings;
#[cfg(test)]
mod light_inspector_command_tests;
pub mod animation_module;
pub mod audio_source_module;
pub mod collider_module;
pub mod cover_module;
pub mod glow_module;
pub mod interactable_module;
pub mod light_settings;
pub mod kinematic_module;
pub mod layer_door_module;
pub mod occluder_module;
pub mod shell;
pub mod player_module;
pub mod particle_emitter_module;
pub mod point_light_module;
pub mod room_camera_module;
pub mod spot_light_module;
pub mod area_light_module;
pub mod script_module;
pub mod world_entry_module;
pub mod world_exit_module;

#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests/controller_pane_layout_tests.rs"]
mod controller_pane_layout_tests;
