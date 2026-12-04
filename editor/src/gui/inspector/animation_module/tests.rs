use super::*;

mod controller_assignment_tests;

#[test]
fn populated_animation_height_matches_drawn_sections() {
    let module = AnimationModule {
        has_clips: true,
        ..Default::default()
    };

    assert_eq!(module.body_layout().height(), 528.0);
}

#[test]
fn empty_animation_height_includes_controller_assignment_actions() {
    let module = AnimationModule::default();

    assert_eq!(module.body_layout().height(), 198.0);
}
