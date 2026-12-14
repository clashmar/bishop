use super::{controller_fixture, loader_tests};
use crate::animation::controller::{
    AnimationController, AnimationControllerId, AnimationControllerManager,
};

#[test]
fn animation_controller_graph_model_round_trips_layout_and_transition_ids(
) -> Result<(), Box<dyn std::error::Error>> {
    let controller = controller_fixture();
    let serialized = ron::to_string(&controller)?;

    assert!(serialized.contains("any_state_position"));
    assert_eq!(serialized.matches("position:").count(), controller.states.len() + 1);
    assert!(serialized.matches("id:").count() > controller.states.len());

    let decoded: AnimationController = ron::from_str(&serialized)?;
    assert_eq!(decoded, controller);
    assert_eq!(ron::to_string(&decoded)?, serialized);
    Ok(())
}

#[test]
fn animation_controller_graph_model_rejects_duplicate_transition_ids(
) -> Result<(), Box<dyn std::error::Error>> {
    let controller_id = AnimationControllerId(900);
    let mut controller = controller_fixture();
    controller.transitions.push(controller.transitions[0].clone());
    let (registry, _, source) = loader_tests::register_controller(controller_id, &controller)?;
    let mut manager = AnimationControllerManager::default();

    let Err(diagnostic) = manager.get_or_load(controller_id, &registry, Some(&source)) else {
        return Err("duplicate transition ids unexpectedly loaded".into());
    };
    assert!(diagnostic.message.contains("duplicate transition id"));
    Ok(())
}
