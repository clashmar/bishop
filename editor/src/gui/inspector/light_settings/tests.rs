use super::LightSettingsControls;
use engine_core::ecs::components::{LightSettings, LightStyle};

#[test]
fn light_inspector_shared_settings_rows_include_pixel_size_only_for_pixel_style() {
    let controls = LightSettingsControls::default();
    let mut settings = LightSettings::default();

    controls.sync(&settings);
    assert_eq!(settings.style, LightStyle::Pixel);
    assert_eq!(controls.rows(), 5);

    settings.style = LightStyle::Smooth;
    controls.sync(&settings);
    assert_eq!(controls.rows(), 4);

    settings.style = LightStyle::Pixel;
    controls.sync(&settings);
    assert_eq!(controls.rows(), 5);
}

#[test]
fn light_inspector_shared_settings_controls_start_without_an_active_edit() {
    let controls = LightSettingsControls::default();

    assert!(!controls.was_input_active());
}

#[test]
fn room_directional_settings_rows_exclude_the_fixed_layer_scope_control() {
    let controls = LightSettingsControls::default();
    let mut settings = LightSettings::default();

    controls.sync(&settings);
    assert_eq!(controls.rows_without_scope(), controls.rows() - 1);

    settings.style = LightStyle::Pixel;
    controls.sync(&settings);
    assert_eq!(controls.rows_without_scope(), controls.rows() - 1);
}
