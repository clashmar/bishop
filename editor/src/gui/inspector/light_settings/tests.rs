use super::{
    LightSettingsControls, SHADOW_SOFTNESS_LABEL_WIDTH, SHADOW_SOFTNESS_MAX,
};
use crate::gui::field_layout::{numeric_slider_rects_with_label_width, normalized_slider_value};
use bishop::prelude::Rect;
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
fn light_inspector_shadow_softness_uses_a_bounded_numeric_slider_with_label_space() {
    let (input, slider) = numeric_slider_rects_with_label_width(
        Rect::new(0.0, 0.0, 320.0, 30.0),
        0.0,
        SHADOW_SOFTNESS_LABEL_WIDTH,
    );

    assert_eq!(SHADOW_SOFTNESS_MAX, 32.0);
    assert_eq!(input.x, SHADOW_SOFTNESS_LABEL_WIDTH);
    assert!(slider.w > 0.0);
    assert_eq!(
        normalized_slider_value(40.0, 0.0, SHADOW_SOFTNESS_MAX, 1),
        SHADOW_SOFTNESS_MAX,
    );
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
