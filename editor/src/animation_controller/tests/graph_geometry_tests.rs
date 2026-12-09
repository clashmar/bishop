use super::graph_fixture;
use crate::animation_controller::geometry::{
    any_state_node_bounds, fit_camera_to_controller,
    graph_to_screen, hit_test_node,
    hit_test_state_input_port, hit_test_state_output_port, hit_test_transition, screen_to_graph,
    state_input_port_position, state_node_bounds, state_output_port_position,
    transition_endpoints_with_positions, GraphNode, GRAPH_PORT_HIT_RADIUS,
};
use bishop::prelude::{Camera2D, Vec2};
use engine_core::animation::controller::{
    AnimationStateId, AnimationTransitionId, ControllerNodePosition,
};

#[test]
fn animation_controller_graph_geometry_round_trips_coordinates_across_zoom_levels() {
    let graph_position = Vec2::new(47.5, -23.25);
    let screen_size = Vec2::new(1280.0, 720.0);

    for zoom in [0.2, 0.5, 1.0, 2.0] {
        let camera = Camera2D {
            target: Vec2::new(12.0, -8.0),
            zoom: Vec2::splat(zoom),
            ..Default::default()
        };
        let screen_position = graph_to_screen(&camera, graph_position, screen_size);
        let restored = screen_to_graph(&camera, screen_position, screen_size);

        assert!((restored - graph_position).length() < 0.001);
    }
}

#[test]
fn animation_controller_graph_geometry_fit_to_view_frames_every_node() {
    let controller = graph_fixture();
    let screen_size = Vec2::new(1280.0, 720.0);
    let mut camera = Camera2D::default();

    fit_camera_to_controller(&mut camera, &controller, screen_size);

    for bounds in [
        any_state_node_bounds(controller.any_state_position),
        state_node_bounds(controller.states[0].position),
        state_node_bounds(controller.states[1].position),
    ] {
        for point in [
            Vec2::new(bounds.x, bounds.y),
            Vec2::new(bounds.x + bounds.w, bounds.y + bounds.h),
        ] {
            let screen = graph_to_screen(&camera, point, screen_size);
            assert!((64.0..=1216.0).contains(&screen.x));
            assert!((64.0..=656.0).contains(&screen.y));
        }
    }
}

#[test]
fn animation_controller_graph_geometry_hit_tests_state_and_any_state_nodes() {
    let controller = graph_fixture();

    assert_eq!(
        hit_test_node(&controller, Vec2::new(0.0, 0.0)),
        Some(GraphNode::State(AnimationStateId(0)))
    );
    assert_eq!(
        hit_test_node(&controller, Vec2::new(320.0, 0.0)),
        Some(GraphNode::State(AnimationStateId(1)))
    );
    assert_eq!(
        hit_test_node(&controller, Vec2::new(-320.0, 0.0)),
        Some(GraphNode::AnyState)
    );
    assert_eq!(hit_test_node(&controller, Vec2::new(150.0, 120.0)), None);
}

#[test]
fn animation_controller_graph_geometry_applies_transient_position_overrides_without_mutation() {
    let controller = graph_fixture();
    let transition = &controller.transitions[0];
    let original = transition_endpoints_with_positions(
        &controller,
        transition.source,
        transition.target,
        &[],
    )
    .expect("authored transition endpoints should exist");
    let preview = transition_endpoints_with_positions(
        &controller,
        transition.source,
        transition.target,
        &[
            (
                GraphNode::State(AnimationStateId(0)),
                ControllerNodePosition { x: 0.0, y: 160.0 },
            ),
            (
                GraphNode::State(AnimationStateId(1)),
                ControllerNodePosition { x: 320.0, y: 160.0 },
            ),
        ],
    )
    .expect("preview endpoints should use transient positions");

    assert_ne!(preview, original);
    assert_eq!(controller.states[0].position.y, 0.0);
    assert_eq!(controller.states[1].position.y, 0.0);
}

#[test]
fn animation_controller_graph_geometry_routes_transitions_between_visible_ports() {
    let controller = graph_fixture();
    let transition = &controller.transitions[0];
    let (start, end) = crate::animation_controller::geometry::transition_endpoints(
        &controller,
        transition.source,
        transition.target,
    )
    .expect("transition endpoints should use the visible state ports");

    assert_eq!(start, state_output_port_position(controller.states[0].position));
    assert_eq!(end, state_input_port_position(controller.states[1].position));
}

#[test]
fn animation_controller_graph_geometry_exposes_state_input_and_output_ports() {
    let controller = graph_fixture();
    let state_id = controller.states[0].id;
    let input = state_input_port_position(controller.states[0].position);
    let output = state_output_port_position(controller.states[0].position);

    assert_eq!(
        hit_test_state_input_port(&controller, input, GRAPH_PORT_HIT_RADIUS),
        Some(state_id)
    );
    assert_eq!(
        hit_test_state_output_port(&controller, output, GRAPH_PORT_HIT_RADIUS),
        Some(state_id)
    );
    assert_eq!(
        hit_test_state_input_port(&controller, output, GRAPH_PORT_HIT_RADIUS),
        None
    );
    assert_eq!(
        hit_test_state_output_port(&controller, input, GRAPH_PORT_HIT_RADIUS),
        None
    );
}

#[test]
fn animation_controller_graph_geometry_hit_tests_transition_edges() {
    let controller = graph_fixture();

    assert_eq!(
        hit_test_transition(&controller, Vec2::new(160.0, 0.0), 8.0),
        Some(AnimationTransitionId(4))
    );
    assert_eq!(
        hit_test_transition(&controller, Vec2::new(160.0, 30.0), 8.0),
        None
    );
}
