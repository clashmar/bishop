use super::{
    SHADOW_FADE_LABEL, SHADOW_FADE_TOOLTIP, SHADOW_SOFTNESS_LABEL,
    SHADOW_SOFTNESS_TOOLTIP, SHADOW_STRENGTH_LABEL, SHADOW_STRENGTH_TOOLTIP,
    SHADOW_SECTION_TITLE, ShadowSettingsSection,
};
use crate::gui::field_layout::{
    LABEL_CONTROL_GAP, LABEL_WIDTH, normalized_slider_value, numeric_slider_rects,
};
use bishop::prelude::Rect;
use engine_core::ecs::components::ShadowSettings;

#[test]
fn shadow_settings_section_uses_compact_labels_in_a_shared_four_row_section() {
    let section = ShadowSettingsSection::default();

    assert_eq!(section.rows(), 4);
    assert_eq!(SHADOW_SECTION_TITLE, "Shadow");
    assert_eq!(SHADOW_SOFTNESS_LABEL, "Softness");
    assert_eq!(SHADOW_STRENGTH_LABEL, "Strength");
    assert_eq!(SHADOW_FADE_LABEL, "Fade");
}

#[test]
fn shadow_settings_labels_explain_each_control_in_tooltips() {
    assert!(SHADOW_SOFTNESS_TOOLTIP.contains("world units"));
    assert!(SHADOW_STRENGTH_TOOLTIP.contains("0 disables"));
    assert!(SHADOW_STRENGTH_TOOLTIP.contains("1 applies full"));
    assert!(SHADOW_FADE_TOOLTIP.contains("linear shadow fading"));
    assert!(SHADOW_FADE_TOOLTIP.contains("0 disables distance attenuation"));
    assert!(SHADOW_FADE_TOOLTIP.contains("1 fully fades"));
}

#[test]
fn shadow_settings_compact_labels_leave_room_for_useful_sliders() {
    let (input, slider) = numeric_slider_rects(Rect::new(0.0, 0.0, 320.0, 30.0), 0.0);

    assert_eq!(input.x, LABEL_WIDTH + LABEL_CONTROL_GAP);
    assert!(slider.w >= 120.0);
    assert_eq!(
        normalized_slider_value(
            ShadowSettings::FADE_STRENGTH_MAX + 0.1,
            ShadowSettings::FADE_STRENGTH_MIN,
            ShadowSettings::FADE_STRENGTH_MAX,
            2,
        ),
        ShadowSettings::FADE_STRENGTH_MAX,
    );
}
