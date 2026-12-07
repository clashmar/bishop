use bishop::prelude::{Camera2D, Color, Vec2, WgpuContext};
use bishop::{Camera, Draw, Text};
use engine_core::animation::controller::{
    AnimationController, AnimationStateId, ControllerNodePosition,
};
use widgets::with_theme;

use crate::canvas::{grid::draw_grid, grid_shader::GridRenderer};

use super::geometry::{any_state_node_bounds, state_node_bounds, transition_endpoints};
use super::interaction::{GraphInteraction, GraphSelection};

const GRAPH_GRID_SIZE: f32 = 48.0;
const NODE_TEXT_SIZE: f32 = 20.0;
const EDGE_ARROW_LENGTH: f32 = 18.0;
const EDGE_ARROW_HALF_WIDTH: f32 = 7.0;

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

    draw_transitions(ctx, controller, interaction.selection());
    draw_any_state(ctx, controller);
    for state in &controller.states {
        draw_state(
            ctx,
            controller.entry_state,
            state.id,
            &state.name,
            state.position,
            interaction.selection(),
        );
    }
    if let Some(marquee) = interaction.marquee_bounds(
        camera,
        Vec2::new(ctx.screen_width(), ctx.screen_height()),
    ) {
        let color = with_theme(|theme| theme.highlight);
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
) {
    for transition in &controller.transitions {
        let Some((start, end)) =
            transition_endpoints(controller, transition.source, transition.target)
        else {
            continue;
        };
        let selected = selection.transitions().contains(&transition.id);
        let color = if selected {
            with_theme(|theme| theme.highlight)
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

fn draw_any_state(ctx: &mut WgpuContext, controller: &AnimationController) {
    let rect = any_state_node_bounds(controller.any_state_position);
    let fill = with_theme(|theme| theme.surface);
    let border = with_theme(|theme| theme.border);
    let text = with_theme(|theme| theme.text_muted);
    ctx.draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    ctx.draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, border);
    ctx.draw_text(
        "Any State",
        rect.x + 14.0,
        rect.y + rect.h / 2.0 + 6.0,
        NODE_TEXT_SIZE,
        text,
    );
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
    let is_selected = selection.states().contains(&state_id);
    let fill = with_theme(|theme| theme.panel);
    let text = with_theme(|theme| theme.text);
    let border = if is_selected {
        with_theme(|theme| theme.highlight)
    } else if is_entry {
        with_theme(|theme| theme.accent)
    } else {
        with_theme(|theme| theme.border)
    };
    ctx.draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    ctx.draw_rectangle_lines(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        if is_selected || is_entry { 4.0 } else { 2.0 },
        border,
    );
    if is_entry {
        ctx.draw_text("ENTRY", rect.x + 12.0, rect.y + 20.0, 12.0, border);
    }
    ctx.draw_text(
        name,
        rect.x + 12.0,
        rect.y + rect.h / 2.0 + NODE_TEXT_SIZE / 3.0,
        NODE_TEXT_SIZE,
        text,
    );
}
