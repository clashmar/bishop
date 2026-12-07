use bishop::prelude::{Camera2D, KeyCode, MouseButton, Rect, Vec2, WgpuContext};
use bishop::Input;
use engine_core::animation::controller::{AnimationController, AnimationStateId, AnimationTransitionId};

use super::geometry::{
    fit_camera_to_controller, hit_test_node, hit_test_transition, marquee_hits, screen_to_graph,
    GraphHit, GraphNode,
};

const MARQUEE_THRESHOLD_PX: f32 = 6.0;
const EDGE_HIT_RADIUS_PX: f32 = 8.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SelectableGraphItem {
    State(AnimationStateId),
    Transition(AnimationTransitionId),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct GraphSelection {
    states: Vec<AnimationStateId>,
    transitions: Vec<AnimationTransitionId>,
}

impl GraphSelection {
    pub(crate) fn states(&self) -> &[AnimationStateId] {
        &self.states
    }

    pub(crate) fn transitions(&self) -> &[AnimationTransitionId] {
        &self.transitions
    }

    pub(crate) fn click(&mut self, item: Option<SelectableGraphItem>, toggle: bool) {
        let Some(item) = item else {
            if !toggle {
                self.clear();
            }
            return;
        };
        if !toggle {
            self.clear();
        }
        self.toggle_item(item, toggle);
    }

    pub(crate) fn marquee(&mut self, hits: Vec<GraphHit>, additive: bool) {
        if !additive {
            self.clear();
        }
        for hit in hits {
            match hit {
                GraphHit::State(state_id) => Self::insert_unique(&mut self.states, state_id),
                GraphHit::Transition(transition_id) => {
                    Self::insert_unique(&mut self.transitions, transition_id)
                }
                GraphHit::AnyState => {}
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.states.clear();
        self.transitions.clear();
    }

    fn toggle_item(&mut self, item: SelectableGraphItem, toggle: bool) {
        match item {
            SelectableGraphItem::State(state_id) => {
                Self::toggle_value(&mut self.states, state_id, toggle);
            }
            SelectableGraphItem::Transition(transition_id) => {
                Self::toggle_value(&mut self.transitions, transition_id, toggle);
            }
        }
    }

    fn toggle_value<T: PartialEq>(values: &mut Vec<T>, value: T, toggle: bool) {
        if toggle {
            if let Some(index) = values.iter().position(|item| *item == value) {
                values.remove(index);
                return;
            }
        }
        Self::insert_unique(values, value);
    }

    fn insert_unique<T: PartialEq>(values: &mut Vec<T>, value: T) {
        if !values.contains(&value) {
            values.push(value);
        }
    }
}

#[derive(Clone, Copy)]
struct Marquee {
    start_screen: Vec2,
    current_screen: Vec2,
    additive: bool,
}

#[derive(Default)]
pub(crate) struct GraphInteraction {
    selection: GraphSelection,
    marquee: Option<Marquee>,
    fit_to_view_requested: bool,
}

impl GraphInteraction {
    pub(crate) fn selection(&self) -> &GraphSelection {
        &self.selection
    }

    pub(crate) fn marquee_bounds(
        &self,
        camera: &Camera2D,
        screen_size: Vec2,
    ) -> Option<Rect> {
        self.marquee.map(|marquee| {
            let start = screen_to_graph(camera, marquee.start_screen, screen_size);
            let end = screen_to_graph(camera, marquee.current_screen, screen_size);
            rect_from_points(start, end)
        })
    }

    pub(crate) fn open_document(&mut self) {
        self.selection.clear();
        self.marquee = None;
        self.fit_to_view_requested = true;
    }

    pub(crate) fn close_document(&mut self) {
        self.selection.clear();
        self.marquee = None;
        self.fit_to_view_requested = false;
    }

    pub(crate) fn update(
        &mut self,
        ctx: &WgpuContext,
        camera: &mut Camera2D,
        controller: &AnimationController,
        ui_blocked: bool,
    ) {
        let screen_size = Vec2::new(ctx.screen_width(), ctx.screen_height());
        if self.fit_to_view_requested {
            fit_camera_to_controller(camera, controller, screen_size);
            self.fit_to_view_requested = false;
        }
        let mouse_screen: Vec2 = ctx.mouse_position().into();
        let mouse_graph = screen_to_graph(camera, mouse_screen, screen_size);
        let additive = ctx.is_key_down(KeyCode::LeftShift) || ctx.is_key_down(KeyCode::RightShift);
        if !ui_blocked && ctx.is_key_pressed(KeyCode::F) {
            fit_camera_to_controller(camera, controller, screen_size);
        }
        if !ui_blocked && ctx.is_mouse_button_pressed(MouseButton::Left) {
            if let Some(item) = selectable_item_at(controller, mouse_graph, camera, screen_size) {
                self.selection.click(Some(item), additive);
            } else if hit_test_node(controller, mouse_graph) == Some(GraphNode::AnyState) {
                self.selection.click(None, additive);
            } else {
                self.marquee = Some(Marquee {
                    start_screen: mouse_screen,
                    current_screen: mouse_screen,
                    additive,
                });
            }
        }

        if ctx.is_mouse_button_down(MouseButton::Left) {
            if let Some(marquee) = &mut self.marquee {
                marquee.current_screen = mouse_screen;
            }
        }

        if ctx.is_mouse_button_released(MouseButton::Left) {
            if let Some(marquee) = self.marquee.take() {
                let current_screen = mouse_screen;
                if (current_screen - marquee.start_screen).length() >= MARQUEE_THRESHOLD_PX {
                    let start = screen_to_graph(camera, marquee.start_screen, screen_size);
                    let end = screen_to_graph(camera, current_screen, screen_size);
                    self.selection.marquee(
                        marquee_hits(controller, rect_from_points(start, end)),
                        marquee.additive,
                    );
                } else {
                    self.selection.click(None, marquee.additive);
                }
            }
        }
    }
}

fn selectable_item_at(
    controller: &AnimationController,
    graph_position: Vec2,
    camera: &Camera2D,
    screen_size: Vec2,
) -> Option<SelectableGraphItem> {
    match hit_test_node(controller, graph_position) {
        Some(GraphNode::State(state_id)) => {
            return Some(SelectableGraphItem::State(state_id));
        }
        Some(GraphNode::AnyState) => return None,
        None => {}
    }
    let tolerance = screen_to_graph(
        camera,
        Vec2::new(EDGE_HIT_RADIUS_PX, 0.0),
        screen_size,
    )
    .distance(screen_to_graph(camera, Vec2::ZERO, screen_size));
    hit_test_transition(controller, graph_position, tolerance)
        .map(SelectableGraphItem::Transition)
}

fn rect_from_points(a: Vec2, b: Vec2) -> Rect {
    let min = a.min(b);
    let max = a.max(b);
    Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
}
