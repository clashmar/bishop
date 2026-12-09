use bishop::prelude::{Camera2D, Color, Vec2, WgpuContext};
use bishop::{Camera, Draw, Text};
use engine_core::animation::controller::{
    AnimationController, AnimationStateId, ControllerNodePosition,
};
use widgets::with_theme;

use crate::canvas::{grid::draw_grid, grid_shader::GridRenderer};
use super::geometry::{
    GraphNode, any_state_node_bounds, any_state_output_port_position, state_input_port_position,
    state_node_bounds, state_output_port_position, transition_endpoints_with_positions,
};
use super::interaction::{GraphInteraction, GraphSelection};

const GRAPH_GRID_SIZE: f32 = 48.0;
const NODE_TEXT_SIZE: f32 = 20.0;
const EDGE_ARROW_LENGTH: f32 = 18.0;
const EDGE_ARROW_HALF_WIDTH: f32 = 7.0;
const PORT_LABEL_SIZE: f32 = 10.0;
const PORT_LABEL_INSET: f32 = 10.0;

pub(crate) fn draw(
    ctx: &mut WgpuContext,
    controller: &AnimationController,
    camera: &Camera2D,
    grid_renderer: Option<&GridRenderer>,
    interaction: &GraphInteraction,
) {
    ctx.clear_background(with_theme(|theme| theme.background));
    if let Some(grid_renderer) = grid_renderer {
        draw_grid(ctx, grid_renderer, camera, GRAPH_GRID_SIZE);
    }
    ctx.set_camera(camera);

    draw_transitions(
        ctx,
        controller,
        interaction.selection(),
        interaction.preview_positions(),
    );
    let any_state_position = interaction
        .preview_positions()
        .iter()
        .find(|(node, _)| *node == GraphNode::AnyState)
        .map(|(_, position)| *position)
        .unwrap_or(controller.any_state_position);
    draw_any_state(ctx, any_state_position);
    for state in &controller.states {
        let position = interaction
            .preview_positions()
            .iter()
            .find(|(node, _)| *node == GraphNode::State(state.id))
            .map(|(_, position)| *position)
            .unwrap_or(state.position);
        draw_state(
            ctx,
            controller.entry_state,
            state.id,
            &state.name,
            position,
            interaction.selection(),
        );
    }
    if let Some((start, end)) = interaction.connection_preview() {
        ctx.draw_line(
            start.x,
            start.y,
            end.x,
            end.y,
            2.0,
            with_theme(|theme| theme.accent.with_alpha(0.7)),
        );
    }
    if let Some(marquee) = interaction.marquee_bounds(
        camera,
        Vec2::new(ctx.screen_width(), ctx.screen_height()),
    ) {
        let color = with_theme(|theme| theme.accent);
        ctx.draw_rectangle(
            marquee.x,
            marquee.y,
            marquee.w,
            marquee.h,
            color.with_alpha(0.12),
        );
        ctx.draw_rectangle_lines(
            marquee.x,
            marquee.y,
            marquee.w,
            marquee.h,
            2.0,
            color,
        );
    }
    ctx.set_default_camera();
}

fn draw_transitions(
    ctx: &mut WgpuContext,
    controller: &AnimationController,
    selection: &GraphSelection,
    preview_positions: &[(GraphNode, ControllerNodePosition)],
) {
    for transition in &controller.transitions {
        let Some((start, end)) = transition_endpoints_with_positions(
            controller,
            transition.source,
            transition.target,
            preview_positions,
        ) else {
            continue;
        };
        let selected = selection.transitions().contains(&transition.id);
        let color = if selected {
            with_theme(|theme| theme.accent)
        } else {
            with_theme(|theme| theme.border)
        };
        ctx.draw_line(
            start.x,
            start.y,
            end.x,
            end.y,
            if selected { 4.0 } else { 2.0 },
            color,
        );
        draw_arrow_head(ctx, start, end, color);
    }
}

fn draw_arrow_head(ctx: &mut WgpuContext, start: Vec2, end: Vec2, color: Color) {
    let direction = (end - start).normalize_or_zero();
    let perpendicular = Vec2::new(-direction.y, direction.x);
    let base = end - direction * EDGE_ARROW_LENGTH;
    let left = base + perpendicular * EDGE_ARROW_HALF_WIDTH;
    let right = base - perpendicular * EDGE_ARROW_HALF_WIDTH;
    ctx.draw_line(end.x, end.y, left.x, left.y, 2.0, color);
    ctx.draw_line(end.x, end.y, right.x, right.y, 2.0, color);
}

fn draw_any_state(ctx: &mut WgpuContext, position: ControllerNodePosition) {
    let rect = any_state_node_bounds(position);
    let fill = with_theme(|theme| theme.surface);
    let border = with_theme(|theme| theme.border);
    let text = with_theme(|theme| theme.text_muted);
    ctx.draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    ctx.draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, border);
    ctx.draw_text(
        "Any State",
        rect.x + 12.0,
        rect.y + 30.0,
        NODE_TEXT_SIZE,
        text,
    );
    let output_port = any_state_output_port_position(position);
    draw_port(ctx, output_port, border);
    draw_output_port_label(ctx, output_port, text);
}

fn draw_state(
    ctx: &mut WgpuContext,
    entry_state: AnimationStateId,
    state_id: AnimationStateId,
    name: &str,
    position: ControllerNodePosition,
    selection: &GraphSelection,
) {
    let rect = state_node_bounds(position);
    let is_entry = state_id == entry_state;
    let is_primary = selection.primary_state() == Some(state_id);
    let is_selected = selection.states().contains(&state_id);
    let fill = with_theme(|theme| theme.panel);
    let text = with_theme(|theme| theme.text);
    let border = with_theme(|theme| {
        if is_primary || (is_entry && !is_selected) {
            theme.accent
        } else if is_selected {
            theme.highlight
        } else {
            theme.border
        }
    });
    ctx.draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    ctx.draw_rectangle_lines(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        if is_primary { 4.0 } else if is_entry || is_selected { 3.0 } else { 2.0 },
        border,
    );
    ctx.draw_text(name, rect.x + 12.0, rect.y + 30.0, NODE_TEXT_SIZE, text);
    let input_port = state_input_port_position(position);
    let output_port = state_output_port_position(position);
    draw_port(ctx, input_port, border);
    draw_port(ctx, output_port, border);
    ctx.draw_text(
        "IN",
        input_port.x + PORT_LABEL_INSET,
        input_port.y + 4.0,
        PORT_LABEL_SIZE,
        text,
    );
    draw_output_port_label(ctx, output_port, text);
}

fn draw_output_port_label(ctx: &mut WgpuContext, port: Vec2, color: Color) {
    let width = ctx.measure_text("OUT", PORT_LABEL_SIZE).width;
    ctx.draw_text(
        "OUT",
        port.x - PORT_LABEL_INSET - width,
        port.y + 4.0,
        PORT_LABEL_SIZE,
        color,
    );
}

fn draw_port(ctx: &mut WgpuContext, position: Vec2, color: Color) {
    let background = with_theme(|theme| theme.background);
    ctx.draw_circle(position.x, position.y, 8.0, background);
    ctx.draw_circle_lines(position.x, position.y, 8.0, 2.0, color);
    ctx.draw_circle(position.x, position.y, 3.0, color);
}
