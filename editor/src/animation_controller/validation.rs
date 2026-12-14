use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationControllerValidationIssue,
    AnimationControllerValidationLocation, validate_animation_controller,
};
use engine_core::ecs::{Animation, Ecs};

/// Validates authored data and clip references on entities assigned to the controller.
pub(crate) fn validate_controller(
    controller_id: AnimationControllerId,
    controller: &AnimationController,
    ecs: &Ecs,
) -> Vec<AnimationControllerValidationIssue> {
    let mut issues = validate_animation_controller(controller);
    let mut assigned_animations = ecs
        .get_store::<Animation>()
        .data
        .iter()
        .filter(|(_, animation)| animation.controller == Some(controller_id))
        .collect::<Vec<_>>();
    assigned_animations.sort_by_key(|(entity, _)| entity.0);

    for state in &controller.states {
        for (entity, animation) in &assigned_animations {
            if !animation.clips.contains_key(&state.clip) {
                issues.push(AnimationControllerValidationIssue::new(
                    AnimationControllerValidationLocation::StateClip(state.id),
                    format!(
                        "state {} references missing animation clip '{}' on entity {}",
                        state.id.0, state.clip, entity.0
                    ),
                ));
            }
        }
    }

    issues
}
