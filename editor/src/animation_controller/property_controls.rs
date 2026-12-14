use crate::animation_controller::condition_editor;
use crate::animation_controller::property_edit::ControllerPropertyEdit;
use bishop::prelude::{Color, Rect, WgpuContext};
use bishop::Text;
use engine_core::animation::ClipId;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationStateId, AnimationTransition,
    ControllerPlayback, TransitionSource,
};
use engine_core::ecs::{Animation, Ecs};
use std::collections::HashSet;
use widgets::constants::{colors, layout};
use widgets::{Checkbox, Dropdown, Widget, WidgetId};

pub(super) const ROW_HEIGHT: f32 = 32.0;
pub(super) const ROW_GAP: f32 = 8.0;
const LABEL_OFFSET: f32 = 21.0;
const STATE_WIDGET_BASE: usize = 0xAC01_0000;
const TRANSITION_WIDGET_BASE: usize = 0xAC02_0000;

pub(super) struct StatePropertiesContext<'a> {
    pub(super) state_id: AnimationStateId,
    pub(super) clip: &'a ClipId,
    pub(super) playback: ControllerPlayback,
    pub(super) controller_id: AnimationControllerId,
    pub(super) ecs: &'a Ecs,
    pub(super) blocked: bool,
}

pub(super) fn draw_state_properties(
    ctx: &mut WgpuContext,
    rect: Rect,
    context: StatePropertiesContext<'_>,
) -> Option<ControllerPropertyEdit> {
    let mut y = rect.y;
    let mut clips = context
        .ecs
        .get_store::<Animation>()
        .data
        .values()
        .filter(|animation| animation.controller == Some(context.controller_id))
        .flat_map(|animation| animation.clips.keys().cloned())
        .collect::<HashSet<_>>();
    clips.insert(context.clip.clone());
    let mut clips = clips.into_iter().collect::<Vec<_>>();
    clips.sort_by_key(|clip| clip.canonical_name().to_owned());
    let clip_label = context.clip.to_string();
    if let Some(selected) = Dropdown::new(
        widget_id(STATE_WIDGET_BASE, context.state_id.0 as usize, 0),
        field_rect(rect, y),
        &clip_label,
        &clips,
        ToString::to_string,
    )
    .filterable()
    .suppressed(context.blocked)
    .show(ctx)
    {
        if &selected != context.clip {
            return Some(ControllerPropertyEdit::StateClip {
                state_id: context.state_id,
                value: selected,
            });
        }
    }
    draw_label(ctx, "Clip", rect.x, y);
    y += ROW_HEIGHT + ROW_GAP;

    let playback_options = ["Loop".to_owned(), "Once".to_owned()];
    let playback_label = playback_label(context.playback);
    if let Some(selected) = Dropdown::new(
        widget_id(STATE_WIDGET_BASE, context.state_id.0 as usize, 1),
        field_rect(rect, y),
        playback_label,
        &playback_options,
        Clone::clone,
    )
    .suppressed(context.blocked)
    .show(ctx)
    {
        let value = if selected == "Once" {
            ControllerPlayback::Once
        } else {
            ControllerPlayback::Loop
        };
        if value != context.playback {
            return Some(ControllerPropertyEdit::StatePlayback {
                state_id: context.state_id,
                value,
            });
        }
    }
    draw_label(ctx, "Playback", rect.x, y);
    None
}

pub(super) fn draw_transition_properties(
    ctx: &mut WgpuContext,
    rect: Rect,
    controller: &AnimationController,
    transition: &AnimationTransition,
    blocked: bool,
) -> Option<ControllerPropertyEdit> {
    let mut y = rect.y;
    let seed = transition.id.0 as usize;
    let sources = std::iter::once(TransitionSource::Any)
        .chain(controller.states.iter().map(|state| TransitionSource::State(state.id)))
        .collect::<Vec<_>>();
    let source_labels = sources
        .iter()
        .map(|source| source_label(*source, controller))
        .collect::<Vec<_>>();
    let current_source = source_label(transition.source, controller);
    if let Some(selected) = Dropdown::new(
        widget_id(TRANSITION_WIDGET_BASE, seed, 0),
        field_rect(rect, y),
        &current_source,
        &source_labels,
        Clone::clone,
    )
    .suppressed(blocked)
    .show(ctx)
    {
        if let Some(index) = source_labels.iter().position(|label| label == &selected) {
            if transition.source != sources[index] {
                return Some(ControllerPropertyEdit::TransitionSource {
                    transition_id: transition.id,
                    value: sources[index],
                });
            }
        }
    }
    draw_label(ctx, "Source", rect.x, y);
    y += ROW_HEIGHT + ROW_GAP;

    let targets = controller
        .states
        .iter()
        .map(|state| state.id)
        .collect::<Vec<_>>();
    let target_labels = targets
        .iter()
        .map(|state_id| state_label(*state_id, controller))
        .collect::<Vec<_>>();
    let current_target = state_label(transition.target, controller);
    if let Some(selected) = Dropdown::new(
        widget_id(TRANSITION_WIDGET_BASE, seed, 1),
        field_rect(rect, y),
        &current_target,
        &target_labels,
        Clone::clone,
    )
    .suppressed(blocked)
    .show(ctx)
    {
        if let Some(index) = target_labels.iter().position(|label| label == &selected) {
            if transition.target != targets[index] {
                return Some(ControllerPropertyEdit::TransitionTarget {
                    transition_id: transition.id,
                    value: targets[index],
                });
            }
        }
    }
    draw_label(ctx, "Target", rect.x, y);
    y += ROW_HEIGHT + ROW_GAP;

    let priority_options = (0..controller.transitions.len()).collect::<Vec<_>>();
    let current_priority = controller
        .transitions
        .iter()
        .position(|item| item.id == transition.id)
        .unwrap_or_default();
    let priority_labels = priority_options
        .iter()
        .map(|index| format!("{}: {}", index + 1, transition_name_at(controller, *index)))
        .collect::<Vec<_>>();
    let priority_label = priority_labels
        .get(current_priority)
        .cloned()
        .unwrap_or_else(|| "Priority".to_owned());
    if let Some(selected) = Dropdown::new(
        widget_id(TRANSITION_WIDGET_BASE, seed, 2),
        field_rect(rect, y),
        &priority_label,
        &priority_labels,
        Clone::clone,
    )
    .suppressed(blocked)
    .show(ctx)
    {
        if let Some(index) = priority_labels.iter().position(|label| label == &selected) {
            if index != current_priority {
                return Some(ControllerPropertyEdit::TransitionPriority {
                    transition_id: transition.id,
                    index,
                });
            }
        }
    }
    draw_label(ctx, "Priority", rect.x, y);
    y += ROW_HEIGHT + ROW_GAP;

    let mut reentry = transition.reenter;
    let reentry_label_width = ctx
        .measure_text("Allow re-entry", layout::FIELD_TEXT_SIZE_16)
        .width;
    let checkbox_size = layout::DEFAULT_CHECKBOX_DIMS;
    let checkbox_rect = Rect::new(
        rect.x + reentry_label_width + layout::INSPECTOR_LABEL_CONTROL_GAP,
        y + (ROW_HEIGHT - checkbox_size) / 2.0,
        checkbox_size,
        checkbox_size,
    );
    if Checkbox::new(checkbox_rect, &mut reentry)
        .blocked(blocked)
        .show(ctx)
    {
        return Some(ControllerPropertyEdit::TransitionReentry {
            transition_id: transition.id,
            value: reentry,
        });
    }
    draw_label(ctx, "Allow re-entry", rect.x, y);
    y += ROW_HEIGHT + ROW_GAP;

    condition_editor::draw(
        ctx,
        Rect::new(rect.x, y, rect.w, rect.h - (y - rect.y)),
        controller,
        transition,
        blocked,
        seed,
    )
}

fn field_rect(rect: Rect, y: f32) -> Rect {
    let label_width = rect.w * 0.34;
    Rect::new(
        rect.x + label_width,
        y,
        rect.w - label_width,
        ROW_HEIGHT,
    )
}

fn draw_label(ctx: &mut WgpuContext, label: &str, x: f32, y: f32) {
    draw_text(ctx, label, x, y + LABEL_OFFSET, colors::DEFAULT_TEXT_COLOR);
}

fn draw_text(ctx: &mut WgpuContext, text: &str, x: f32, y: f32, color: Color) {
    ctx.draw_text(text, x, y, layout::FIELD_TEXT_SIZE_16, color);
}

fn widget_id(base: usize, entity_id: usize, suffix: usize) -> WidgetId {
    WidgetId(base.wrapping_add(entity_id.wrapping_mul(8)).wrapping_add(suffix))
}

fn playback_label(playback: ControllerPlayback) -> &'static str {
    match playback {
        ControllerPlayback::Loop => "Loop",
        ControllerPlayback::Once => "Once",
    }
}

fn source_label(source: TransitionSource, controller: &AnimationController) -> String {
    match source {
        TransitionSource::Any => "Any State".to_owned(),
        TransitionSource::State(state_id) => state_label(state_id, controller),
    }
}

fn state_label(state_id: AnimationStateId, controller: &AnimationController) -> String {
    controller
        .states
        .iter()
        .find(|state| state.id == state_id)
        .map(|state| format!("{} ({})", state.clip, state.id.0))
        .unwrap_or_else(|| format!("Missing state ({})", state_id.0))
}

fn transition_name_at(controller: &AnimationController, index: usize) -> String {
    controller
        .transitions
        .get(index)
        .map(|transition| format!("Transition {}", transition.id.0))
        .unwrap_or_else(|| "Missing transition".to_owned())
}
