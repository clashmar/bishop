use bishop::prelude::{Camera2D, Rect, Vec2};
use engine_core::animation::controller::{
    AnimationController, AnimationStateId, AnimationTransitionId, ControllerNodePosition,
    TransitionSource,
};

const STATE_NODE_SIZE: Vec2 = Vec2::new(208.0, 96.0);
const ANY_STATE_NODE_SIZE: Vec2 = Vec2::new(152.0, 64.0);
pub(crate) const GRAPH_PORT_HIT_RADIUS: f32 = 14.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GraphNode {
    AnyState,
    State(AnimationStateId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GraphHit {
    AnyState,
    State(AnimationStateId),
    Transition(AnimationTransitionId),
}

#[cfg(test)]
pub(crate) fn graph_to_screen(camera: &Camera2D, position: Vec2, screen_size: Vec2) -> Vec2 {
    camera.world_to_screen(position, screen_size.x, screen_size.y)
}

pub(crate) fn screen_to_graph(camera: &Camera2D, position: Vec2, screen_size: Vec2) -> Vec2 {
    camera.screen_to_world(position, screen_size.x, screen_size.y)
}

pub(crate) fn hit_test_node(
    controller: &AnimationController,
    graph_position: Vec2,
) -> Option<GraphNode> {
    controller
        .states
        .iter()
        .rev()
        .find(|state| {
            node_bounds(state.position, STATE_NODE_SIZE).contains(graph_position)
        })
        .map(|state| GraphNode::State(state.id))
        .or_else(|| {
            node_bounds(controller.any_state_position, ANY_STATE_NODE_SIZE)
                .contains(graph_position)
                .then_some(GraphNode::AnyState)
        })
}

pub(crate) fn hit_test_transition(
    controller: &AnimationController,
    graph_position: Vec2,
    tolerance: f32,
) -> Option<AnimationTransitionId> {
    controller
        .transitions
        .iter()
        .rev()
        .find(|transition| {
            transition_endpoints(controller, transition.source, transition.target).is_some_and(
                |(start, end)| point_segment_distance_squared(graph_position, start, end)
                    <= tolerance * tolerance,
            )
        })
        .map(|transition| transition.id)
}

pub(crate) fn marquee_hits(controller: &AnimationController, marquee: Rect) -> Vec<GraphHit> {
    let mut hits = Vec::new();
    if rects_intersect(marquee, node_bounds(controller.any_state_position, ANY_STATE_NODE_SIZE)) {
        hits.push(GraphHit::AnyState);
    }
    for state in &controller.states {
        if rects_intersect(marquee, node_bounds(state.position, STATE_NODE_SIZE)) {
            hits.push(GraphHit::State(state.id));
        }
    }
    for transition in &controller.transitions {
        if transition_endpoints(controller, transition.source, transition.target)
            .is_some_and(|(start, end)| segment_intersects_rect(start, end, marquee))
        {
            hits.push(GraphHit::Transition(transition.id));
        }
    }
    hits
}

pub(crate) fn state_node_bounds(position: ControllerNodePosition) -> Rect {
    node_bounds(position, STATE_NODE_SIZE)
}

pub(crate) fn any_state_node_bounds(position: ControllerNodePosition) -> Rect {
    node_bounds(position, ANY_STATE_NODE_SIZE)
}

pub(crate) fn state_input_port_position(position: ControllerNodePosition) -> Vec2 {
    let bounds = state_node_bounds(position);
    Vec2::new(bounds.x, bounds.y + bounds.h / 2.0)
}

pub(crate) fn state_output_port_position(position: ControllerNodePosition) -> Vec2 {
    let bounds = state_node_bounds(position);
    Vec2::new(bounds.x + bounds.w, bounds.y + bounds.h / 2.0)
}

pub(crate) fn any_state_output_port_position(position: ControllerNodePosition) -> Vec2 {
    let bounds = any_state_node_bounds(position);
    Vec2::new(bounds.x + bounds.w, bounds.y + bounds.h / 2.0)
}

pub(crate) fn hit_test_state_input_port(
    controller: &AnimationController,
    position: Vec2,
    radius: f32,
) -> Option<AnimationStateId> {
    controller.states.iter().find_map(|state| {
        (state_input_port_position(state.position).distance(position) <= radius)
            .then_some(state.id)
    })
}

pub(crate) fn hit_test_state_output_port(
    controller: &AnimationController,
    position: Vec2,
    radius: f32,
) -> Option<AnimationStateId> {
    controller.states.iter().find_map(|state| {
        (state_output_port_position(state.position).distance(position) <= radius)
            .then_some(state.id)
    })
}

pub(crate) fn fit_camera_to_controller(
    camera: &mut Camera2D,
    controller: &AnimationController,
    screen_size: Vec2,
) {
    let mut bounds = any_state_node_bounds(controller.any_state_position);
    for state in &controller.states {
        bounds = union(bounds, state_node_bounds(state.position));
    }

    let screen_size = screen_size.max(Vec2::ONE);
    let available = (screen_size - Vec2::splat(128.0)).max(Vec2::ONE);
    let world_scale = (available.x / bounds.w.max(1.0)).min(available.y / bounds.h.max(1.0));
    let scale = world_scale.max(f32::EPSILON);
    camera.target = Vec2::new(bounds.x + bounds.w / 2.0, bounds.y + bounds.h / 2.0);
    camera.zoom = Vec2::new(2.0 * scale / screen_size.x, 2.0 * scale / screen_size.y);
    camera.rotation = 0.0;
    camera.offset = Vec2::ZERO;
    camera.viewport = None;
}

fn union(a: Rect, b: Rect) -> Rect {
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = (a.x + a.w).max(b.x + b.w);
    let bottom = (a.y + a.h).max(b.y + b.h);
    Rect::new(left, top, right - left, bottom - top)
}

fn node_bounds(position: ControllerNodePosition, size: Vec2) -> Rect {
    Rect::new(
        position.x - size.x / 2.0,
        position.y - size.y / 2.0,
        size.x,
        size.y,
    )
}

pub(crate) fn transition_endpoints(
    controller: &AnimationController,
    source: TransitionSource,
    target: AnimationStateId,
) -> Option<(Vec2, Vec2)> {
    transition_endpoints_with_positions(controller, source, target, &[])
}

pub(crate) fn transition_endpoints_with_positions(
    controller: &AnimationController,
    source: TransitionSource,
    target: AnimationStateId,
    positions: &[(GraphNode, ControllerNodePosition)],
) -> Option<(Vec2, Vec2)> {
    let any_position = positions
        .iter()
        .find(|(node, _)| *node == GraphNode::AnyState)
        .map(|(_, position)| *position)
        .unwrap_or(controller.any_state_position);
    let source_position = match source {
        TransitionSource::Any => any_state_output_port_position(any_position),
        TransitionSource::State(state_id) => {
            let position = positions
                .iter()
                .find(|(node, _)| *node == GraphNode::State(state_id))
                .map(|(_, position)| *position)
                .or_else(|| {
                    controller
                        .states
                        .iter()
                        .find(|state| state.id == state_id)
                        .map(|state| state.position)
                })?;
            state_output_port_position(position)
        }
    };
    let target_position = positions
        .iter()
        .find(|(node, _)| *node == GraphNode::State(target))
        .map(|(_, position)| *position)
        .or_else(|| {
            controller
                .states
                .iter()
                .find(|state| state.id == target)
                .map(|state| state.position)
        })?;
    let target_port = state_input_port_position(target_position);
    (source_position != target_port).then_some((source_position, target_port))
}

fn point_segment_distance_squared(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let segment = end - start;
    let length_squared = segment.length_squared();
    if length_squared <= f32::EPSILON {
        return point.distance_squared(start);
    }
    let projection = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    point.distance_squared(start + segment * projection)
}

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.x <= b.x + b.w && a.x + a.w >= b.x && a.y <= b.y + b.h && a.y + a.h >= b.y
}

fn segment_intersects_rect(start: Vec2, end: Vec2, rect: Rect) -> bool {
    let delta = end - start;
    let mut near = 0.0_f32;
    let mut far = 1.0_f32;
    let edges = [
        (-delta.x, start.x - rect.x),
        (delta.x, rect.x + rect.w - start.x),
        (-delta.y, start.y - rect.y),
        (delta.y, rect.y + rect.h - start.y),
    ];

    for (direction, distance) in edges {
        if direction.abs() <= f32::EPSILON {
            if distance < 0.0 {
                return false;
            }
            continue;
        }
        let ratio = distance / direction;
        if direction < 0.0 {
            near = near.max(ratio);
        } else {
            far = far.min(ratio);
        }
        if near > far {
            return false;
        }
    }
    true
}
