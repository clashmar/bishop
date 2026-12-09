use bishop::prelude::{Camera2D, KeyCode, MouseButton, Rect, Vec2, WgpuContext};
use bishop::Input;
use engine_core::animation::controller::{
    AnimationController, AnimationStateId, AnimationTransitionId, ControllerNodePosition,
    TransitionSource,
};
use widgets::{ContextMenu, ContextMenuItem, WidgetId};

use crate::commands::animation_controller::graph_operations::GraphEdit;

use super::actions::{
    GraphMenuAction, GraphMenuTarget, GraphShortcut, context_action, shortcut_for,
};
use super::drag::{ConnectionPreview, NodeDrag};
pub(crate) use super::selection::{GraphSelection, SelectableGraphItem};

use super::geometry::{
    any_state_output_port_position, fit_camera_to_controller,
    hit_test_node, hit_test_state_input_port, hit_test_state_output_port, hit_test_transition,
    marquee_hits, screen_to_graph, state_node_bounds, state_output_port_position, GraphNode,
    GRAPH_PORT_HIT_RADIUS,
};

const MARQUEE_THRESHOLD_PX: f32 = 6.0;
const EDGE_HIT_RADIUS_PX: f32 = 8.0;
const CONTEXT_MENU_ID: WidgetId = WidgetId(0xA11C_0001);

#[derive(Clone, Copy)]
struct Marquee {
    start_screen: Vec2,
    current_screen: Vec2,
    additive: bool,
}

#[derive(Clone, Copy)]
struct StatePress {
    state_id: AnimationStateId,
    start_screen: Vec2,
    start_graph: Vec2,
    additive: bool,
}

#[derive(Clone, Copy)]
enum ContextTarget {
    Background(ControllerNodePosition),
    AnyState(ControllerNodePosition),
    State(AnimationStateId),
    Transition(AnimationTransitionId),
}

#[derive(Default)]
pub(crate) struct GraphInteraction {
    selection: GraphSelection,
    marquee: Option<Marquee>,
    state_press: Option<StatePress>,
    drag: Option<NodeDrag>,
    pending_position_preview: Vec<(GraphNode, ControllerNodePosition)>,
    connecting: Option<ConnectionPreview>,
    context_target: Option<ContextTarget>,
    context_screen_position: Vec2,
    fit_to_view_requested: bool,
}

impl GraphInteraction {
    pub(crate) fn selection(&self) -> &GraphSelection {
        &self.selection
    }

    pub(crate) fn has_selection(&self) -> bool {
        !self.selection.states.is_empty() || !self.selection.transitions.is_empty()
    }

    pub(crate) fn connection_preview(&self) -> Option<(Vec2, Vec2)> {
        self.connecting.map(|connection| (connection.start, connection.end))
    }

    pub(crate) fn preview_positions(&self) -> &[(GraphNode, ControllerNodePosition)] {
        self.drag
            .as_ref()
            .map(|drag| drag.preview_positions.as_slice())
            .unwrap_or(&self.pending_position_preview)
    }

    pub(crate) fn preserve_drag_preview(&mut self, drag: &NodeDrag) {
        self.pending_position_preview = drag.preview_positions.clone();
    }

    pub(crate) fn clear_position_preview(&mut self) {
        self.pending_position_preview.clear();
    }

    pub(crate) fn marquee_bounds(&self, camera: &Camera2D, screen_size: Vec2) -> Option<Rect> {
        self.marquee.map(|marquee| {
            let start = screen_to_graph(camera, marquee.start_screen, screen_size);
            let end = screen_to_graph(camera, marquee.current_screen, screen_size);
            rect_from_points(start, end)
        })
    }

    pub(crate) fn open_document(&mut self) {
        self.selection.clear();
        self.marquee = None;
        self.state_press = None;
        self.drag = None;
        self.pending_position_preview.clear();
        self.connecting = None;
        self.context_target = None;
        self.fit_to_view_requested = true;
    }

    pub(crate) fn close_document(&mut self) {
        self.selection.clear();
        self.marquee = None;
        self.state_press = None;
        self.drag = None;
        self.pending_position_preview.clear();
        self.connecting = None;
        self.context_target = None;
        self.fit_to_view_requested = false;
    }

    pub(crate) fn apply_edit_result(
        &mut self,
        edit: &GraphEdit,
        created_state_id: Option<AnimationStateId>,
        created_transition_id: Option<AnimationTransitionId>,
    ) {
        if matches!(
            edit,
            GraphEdit::DeleteStates { .. }
                | GraphEdit::DeleteTransition { .. }
                | GraphEdit::DeleteTransitions { .. }
        ) {
            self.selection.clear();
        }
        if let Some(state_id) = created_state_id {
            self.selection.select_state(state_id);
        } else if let Some(transition_id) = created_transition_id {
            self.selection.select_transition(transition_id);
        }
    }

    pub(crate) fn update(
        &mut self,
        ctx: &mut WgpuContext,
        camera: &mut Camera2D,
        controller: &AnimationController,
        ui_blocked: bool,
    ) -> Option<GraphEdit> {
        let screen_size = Vec2::new(ctx.screen_width(), ctx.screen_height());
        if self.fit_to_view_requested {
            fit_camera_to_controller(camera, controller, screen_size);
            self.fit_to_view_requested = false;
        }
        let mouse_screen: Vec2 = ctx.mouse_position().into();
        let mouse_graph = screen_to_graph(camera, mouse_screen, screen_size);
        let graph_position = ControllerNodePosition {
            x: mouse_graph.x,
            y: mouse_graph.y,
        };
        let additive = ctx.is_key_down(KeyCode::LeftShift) || ctx.is_key_down(KeyCode::RightShift);
        let control =
            ctx.is_key_down(KeyCode::LeftControl) || ctx.is_key_down(KeyCode::RightControl);

        if !ui_blocked && ctx.is_mouse_button_pressed(MouseButton::Right) {
            let target = context_target_at(controller, mouse_graph, graph_position);
            match target {
                ContextTarget::State(state_id) => {
                    self.selection.click(Some(SelectableGraphItem::State(state_id)), false);
                }
                ContextTarget::Transition(transition_id) => {
                    self.selection
                        .click(Some(SelectableGraphItem::Transition(transition_id)), false);
                }
                ContextTarget::Background(_) | ContextTarget::AnyState(_) => {}
            }
            self.context_target = Some(target);
            self.context_screen_position = mouse_screen;
        }
        if let Some(action) = show_context_menu(self, ctx) {
            let edit = self
                .context_target
                .map(menu_target)
                .and_then(|target| context_action(target, action));
            self.context_target = None;
            if let Some(edit) = edit {
                self.cancel_transient_gestures();
                return Some(edit);
            }
        }

        if !ui_blocked && ctx.is_key_pressed(KeyCode::F) {
            fit_camera_to_controller(camera, controller, screen_size);
        }
        if !ui_blocked {
            let shortcut = [
                KeyCode::N,
                KeyCode::D,
                KeyCode::Delete,
                KeyCode::Backspace,
                KeyCode::C,
                KeyCode::Escape,
            ]
            .into_iter()
            .find_map(|key| {
                ctx.is_key_pressed(key)
                    .then(|| shortcut_for(key, control))
                    .flatten()
            });
            if let Some(shortcut) = shortcut {
                if let Some(edit) = self.apply_shortcut(shortcut, controller, graph_position) {
                    self.cancel_transient_gestures();
                    return Some(edit);
                }
            }
        }

        if !ui_blocked
            && ctx.is_mouse_button_pressed(MouseButton::Left)
            && self.connecting.is_none()
        {
            if let Some((source, start)) = source_port_at(controller, mouse_graph) {
                self.connecting = Some(ConnectionPreview {
                    source,
                    start,
                    end: mouse_graph,
                });
            } else if let Some(item) =
                selectable_item_at(controller, mouse_graph, camera, screen_size)
            {
                match item {
                    SelectableGraphItem::State(state_id) => {
                        self.state_press = Some(StatePress {
                            state_id,
                            start_screen: mouse_screen,
                            start_graph: mouse_graph,
                            additive,
                        });
                    }
                    SelectableGraphItem::Transition(_) => {
                        self.selection.click(Some(item), additive);
                    }
                }
            } else if hit_test_node(controller, mouse_graph) == Some(GraphNode::AnyState) {
                self.selection.click(None, additive);
                self.drag = Some(NodeDrag::new(
                    mouse_graph,
                    vec![(GraphNode::AnyState, controller.any_state_position)],
                ));
            } else {
                if !additive {
                    self.selection.clear();
                }
                self.marquee = Some(Marquee {
                    start_screen: mouse_screen,
                    current_screen: mouse_screen,
                    additive,
                });
            }
        }

        if ctx.is_mouse_button_down(MouseButton::Left) {
            if let Some(press) = self.state_press {
                if (mouse_screen - press.start_screen).length() >= MARQUEE_THRESHOLD_PX {
                    self.selection
                        .prepare_state_drag(press.state_id, press.additive);
                    let positions = self
                        .selection
                        .states
                        .iter()
                        .filter_map(|selected| {
                            controller
                                .states
                                .iter()
                                .find(|state| state.id == *selected)
                                .map(|state| (GraphNode::State(*selected), state.position))
                        })
                        .collect();
                    self.drag = Some(NodeDrag::new(press.start_graph, positions));
                    self.state_press = None;
                }
            }
            if let Some(connection) = &mut self.connecting {
                connection.end = mouse_graph;
            }
            if let Some(drag) = &mut self.drag {
                drag.update(mouse_graph);
            }
            if let Some(marquee) = &mut self.marquee {
                marquee.current_screen = mouse_screen;
            }
        }

        if ctx.is_mouse_button_released(MouseButton::Left) {
            if let Some(connection) = self.connecting.take() {
                if let Some(target) = hit_test_state_input_port(
                    controller,
                    mouse_graph,
                    GRAPH_PORT_HIT_RADIUS,
                ) {
                    return Some(GraphEdit::AddTransition {
                        source: connection.source,
                        target,
                    });
                }
            } else if let Some(drag) = self.drag.take() {
                if drag.did_move() {
                    self.preserve_drag_preview(&drag);
                    return Some(drag.finish());
                }
            } else if let Some(press) = self.state_press.take() {
                self.selection.click(
                    Some(SelectableGraphItem::State(press.state_id)),
                    press.additive,
                );
            }
            if let Some(marquee) = self.marquee.take() {
                if (mouse_screen - marquee.start_screen).length() >= MARQUEE_THRESHOLD_PX {
                    let start = screen_to_graph(camera, marquee.start_screen, screen_size);
                    let end = screen_to_graph(camera, mouse_screen, screen_size);
                    self.selection.marquee(
                        marquee_hits(controller, rect_from_points(start, end)),
                        marquee.additive,
                    );
                } else {
                    self.selection.click(None, marquee.additive);
                }
            }
        }
        None
    }

    fn cancel_transient_gestures(&mut self) {
        self.drag = None;
        self.state_press = None;
        self.connecting = None;
        self.marquee = None;
    }

    fn apply_shortcut(
        &mut self,
        shortcut: GraphShortcut,
        controller: &AnimationController,
        position: ControllerNodePosition,
    ) -> Option<GraphEdit> {
        match shortcut {
            GraphShortcut::AddState => Some(GraphEdit::AddState { position }),
            GraphShortcut::Duplicate => self
                .selection
                .states
                .last()
                .copied()
                .map(|state_id| GraphEdit::DuplicateState { state_id }),
            GraphShortcut::Delete => {
                if !self.selection.states.is_empty() {
                    Some(GraphEdit::DeleteStates {
                        state_ids: self.selection.states.clone(),
                    })
                } else if !self.selection.transitions.is_empty() {
                    Some(GraphEdit::DeleteTransitions {
                        transition_ids: self.selection.transitions.clone(),
                    })
                } else {
                    None
                }
            }
            GraphShortcut::Connect => {
                if let Some(state_id) = self.selection.states.last().copied() {
                    if let Some(state) = controller
                        .states
                        .iter()
                        .find(|state| state.id == state_id)
                    {
                        let rect = state_node_bounds(state.position);
                        let start = Vec2::new(rect.x + rect.w, rect.y + rect.h / 2.0);
                        self.connecting = Some(ConnectionPreview {
                            source: TransitionSource::State(state_id),
                            start,
                            end: Vec2::new(position.x, position.y),
                        });
                    }
                }
                None
            }
            GraphShortcut::ClearSelection => {
                self.selection.clear();
                self.connecting = None;
                None
            }
        }
    }
}

fn show_context_menu(
    interaction: &mut GraphInteraction,
    ctx: &mut WgpuContext,
) -> Option<GraphMenuAction> {
    let target = interaction.context_target?;
    let actions = context_menu_items(menu_target(target));
    let items = actions
        .into_iter()
        .map(|(label, action)| ContextMenuItem {
            label: label.to_string(),
            value: action,
        })
        .collect::<Vec<_>>();
    ContextMenu::new(CONTEXT_MENU_ID, interaction.context_screen_position, &items).show(ctx)
}

fn context_menu_items(target: GraphMenuTarget) -> Vec<(&'static str, GraphMenuAction)> {
    match target {
        GraphMenuTarget::Background(_) => vec![("Add State", GraphMenuAction::AddState)],
        GraphMenuTarget::State(_) => vec![
            ("Set as Entry", GraphMenuAction::SetEntry),
            ("Duplicate State", GraphMenuAction::DuplicateState),
            ("Delete State", GraphMenuAction::DeleteState),
        ],
        GraphMenuTarget::Transition(_) => vec![
            ("Move Earlier", GraphMenuAction::Earlier),
            ("Move Later", GraphMenuAction::Later),
            ("Delete Transition", GraphMenuAction::DeleteTransition),
        ],
    }
}

fn menu_target(target: ContextTarget) -> GraphMenuTarget {
    match target {
        ContextTarget::Background(position) => GraphMenuTarget::Background(position),
        ContextTarget::State(state_id) => GraphMenuTarget::State(state_id),
        ContextTarget::Transition(transition_id) => GraphMenuTarget::Transition(transition_id),
        ContextTarget::AnyState(position) => GraphMenuTarget::Background(position),
    }
}

fn context_target_at(
    controller: &AnimationController,
    position: Vec2,
    graph_position: ControllerNodePosition,
) -> ContextTarget {
    match hit_test_node(controller, position) {
        Some(GraphNode::State(state_id)) => ContextTarget::State(state_id),
        Some(GraphNode::AnyState) => ContextTarget::AnyState(graph_position),
        None => hit_test_transition(controller, position, EDGE_HIT_RADIUS_PX)
            .map(ContextTarget::Transition)
            .unwrap_or(ContextTarget::Background(ControllerNodePosition {
                x: position.x,
                y: position.y,
            })),
    }
}

fn source_port_at(
    controller: &AnimationController,
    position: Vec2,
) -> Option<(TransitionSource, Vec2)> {
    let any_port = any_state_output_port_position(controller.any_state_position);
    if (any_port - position).length() <= GRAPH_PORT_HIT_RADIUS {
        return Some((TransitionSource::Any, any_port));
    }
    hit_test_state_output_port(controller, position, GRAPH_PORT_HIT_RADIUS).and_then(|state_id| {
        controller
            .states
            .iter()
            .find(|state| state.id == state_id)
            .map(|state| {
                (
                    TransitionSource::State(state_id),
                    state_output_port_position(state.position),
                )
            })
    })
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
    let tolerance = screen_to_graph(camera, Vec2::new(EDGE_HIT_RADIUS_PX, 0.0), screen_size)
        .distance(screen_to_graph(camera, Vec2::ZERO, screen_size));
    hit_test_transition(controller, graph_position, tolerance)
        .map(SelectableGraphItem::Transition)
}

fn rect_from_points(a: Vec2, b: Vec2) -> Rect {
    let min = a.min(b);
    let max = a.max(b);
    Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
}
