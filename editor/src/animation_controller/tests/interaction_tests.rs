use super::graph_fixture;
use crate::animation_controller::drag::NodeDrag;
use crate::animation_controller::geometry::GraphNode;
use crate::animation_controller::interaction::GraphInteraction;
use crate::commands::animation_controller::graph_operations::apply_graph_edit;
use bishop::prelude::Vec2;
use engine_core::animation::controller::ControllerNodePosition;

#[test]
fn animation_controller_graph_drag_preview_remains_until_committed_position_is_drawn() {
    let controller = graph_fixture();
    let state_id = controller.states[0].id;
    let mut drag = NodeDrag::new(
        Vec2::ZERO,
        vec![(GraphNode::State(state_id), controller.states[0].position)],
    );
    drag.update(Vec2::new(120.0, 80.0));

    let mut interaction = GraphInteraction::default();
    interaction.preserve_drag_preview(&drag);
    assert_eq!(
        interaction.preview_positions(),
        &[(
            GraphNode::State(state_id),
            ControllerNodePosition { x: 120.0, y: 80.0 },
        )]
    );

    let committed = apply_graph_edit(&controller, drag.finish())
        .expect("drag edit should produce a valid controller")
        .controller;
    interaction.clear_position_preview();

    assert!(interaction.preview_positions().is_empty());
    assert_eq!(committed.states[0].position, ControllerNodePosition { x: 120.0, y: 80.0 });
}
