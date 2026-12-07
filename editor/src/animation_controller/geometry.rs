use bishop::prelude::{Camera2D, Rect, Vec2};
use engine_core::animation::controller::{
    AnimationController, AnimationStateId, AnimationTransitionId, ControllerNodePosition,
    TransitionSource,
};

const STATE_NODE_SIZE: Vec2 = Vec2::new(208.0, 96.0);
const ANY_STATE_NODE_SIZE: Vec2 = Vec2::new(152.0, 64.0);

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
    let (source_position, source_size) = match source {
        TransitionSource::Any => (controller.any_state_position, ANY_STATE_NODE_SIZE),
        TransitionSource::State(state_id) => (
            controller
                .states
                .iter()
                .find(|state| state.id == state_id)?
                .position,
            STATE_NODE_SIZE,
        ),
    };
    let target_position = controller
        .states
        .iter()
        .find(|state| state.id == target)?
        .position;
    let source = position_vec(source_position);
    let target = position_vec(target_position);
    let direction = target - source;
    if direction.length_squared() <= f32::EPSILON {
        return None;
    }
    let source_edge = edge_point(source, direction, source_size);
    let target_edge = edge_point(target, -direction, STATE_NODE_SIZE);
    Some((source_edge, target_edge))
}

fn edge_point(center: Vec2, direction: Vec2, size: Vec2) -> Vec2 {
    let half_size = size / 2.0;
    let scale = 1.0 / (direction.x.abs() / half_size.x).max(direction.y.abs() / half_size.y);
    center + direction * scale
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

fn position_vec(position: ControllerNodePosition) -> Vec2 {
    Vec2::new(position.x, position.y)
}
