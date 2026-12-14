use crate::animation_controller::condition_operand_editor::{
    self, ConditionOperandContext,
};
use crate::animation_controller::property_edit::ControllerPropertyEdit;
use bishop::prelude::{Rect, WgpuContext};
use bishop::Text;
use engine_core::animation::controller::{
    AnimationController, AnimationTransition, ControllerPlayback, TransitionCondition,
    TransitionSource,
};
use engine_core::ecs::component_registry::COMPONENTS;
use engine_core::ecs::reflect_field::{ConditionFieldDescriptor, ConditionFieldType};
use widgets::constants::{colors, layout};
use widgets::{Button, Dropdown, Widget, WidgetId};

const ROW_HEIGHT: f32 = 30.0;
const ROW_GAP: f32 = 6.0;
const LABEL_OFFSET: f32 = 20.0;
const CONDITION_ID_BASE: usize = 0xAC00_0000;

pub(crate) fn editor_height(
    controller: &AnimationController,
    transition: &AnimationTransition,
) -> f32 {
    let condition_rows = transition
        .conditions
        .iter()
        .map(condition_row_count)
        .sum::<f32>()
        * (ROW_HEIGHT + ROW_GAP);
    let action_rows = if source_allows_clip_finished(controller, transition.source) {
        2.0
    } else {
        1.0
    };
    ROW_HEIGHT * action_rows + ROW_GAP * action_rows + condition_rows
}

pub(crate) fn draw(
    ctx: &mut WgpuContext,
    rect: Rect,
    controller: &AnimationController,
    transition: &AnimationTransition,
    blocked: bool,
    widget_seed: usize,
) -> Option<ControllerPropertyEdit> {
    let mut y = rect.y;
    if Button::new(centered_action_rect(rect, y), "Add condition")
        .blocked(blocked)
        .show(ctx)
    {
        let mut conditions = transition.conditions.clone();
        conditions.push(default_component_condition()?);
        return Some(ControllerPropertyEdit::TransitionConditions {
            transition_id: transition.id,
            value: conditions,
        });
    }
    y += ROW_HEIGHT + ROW_GAP;
    if source_allows_clip_finished(controller, transition.source) {
        if Button::new(centered_action_rect(rect, y), "Add Clip Finished")
            .blocked(blocked)
            .show(ctx)
        {
            let mut conditions = transition.conditions.clone();
            conditions.push(TransitionCondition::ClipFinished);
            return Some(ControllerPropertyEdit::TransitionConditions {
                transition_id: transition.id,
                value: conditions,
            });
        }
        y += ROW_HEIGHT + ROW_GAP;
    }

    for (index, condition) in transition.conditions.iter().enumerate() {
        draw_label(ctx, &format!("Condition {}", index + 1), rect.x, y);
        let remove_rect = Rect::new(rect.x + rect.w - 74.0, y, 74.0, ROW_HEIGHT);
        if Button::new(remove_rect, "Remove")
            .blocked(blocked)
            .show(ctx)
        {
            let mut conditions = transition.conditions.clone();
            conditions.remove(index);
            return Some(ControllerPropertyEdit::TransitionConditions {
                transition_id: transition.id,
                value: conditions,
            });
        }
        y += ROW_HEIGHT + ROW_GAP;
        match condition {
            TransitionCondition::ClipFinished => {
                draw_label(ctx, "Clip Finished", rect.x, y);
                let replace_rect = Rect::new(rect.x + rect.w - 150.0, y, 150.0, ROW_HEIGHT);
                if Button::new(replace_rect, "Use component field")
                    .blocked(blocked)
                    .show(ctx)
                {
                    let mut conditions = transition.conditions.clone();
                    conditions[index] = default_component_condition()?;
                    return Some(ControllerPropertyEdit::TransitionConditions {
                        transition_id: transition.id,
                        value: conditions,
                    });
                }
                y += ROW_HEIGHT + ROW_GAP;
            }
            TransitionCondition::ComponentField {
                component_type,
                field_name,
                operator,
                value,
            } => {
                let condition_seed = widget_seed
                    .wrapping_add(CONDITION_ID_BASE)
                    .wrapping_add(index.wrapping_mul(16));
                if let Some(edit) = draw_component_type(
                    ctx,
                    rect,
                    y,
                    ComponentConditionContext {
                        transition,
                        condition_index: index,
                        component_type,
                        condition_seed,
                        blocked,
                    },
                ) {
                    return Some(edit);
                }
                y += ROW_HEIGHT + ROW_GAP;

                let fields = condition_fields(component_type);
                let selected_field = fields.iter().find(|field| field.name == field_name);
                if should_show_field_selector(fields, field_name) {
                    let field_labels = fields
                        .iter()
                        .map(|field| field.name.to_owned())
                        .collect::<Vec<_>>();
                    draw_label(ctx, "Field", rect.x, y);
                    let field_label = if selected_field.is_some() {
                        field_name.clone()
                    } else {
                        format!("{field_name} (unsupported)")
                    };
                    if let Some(selected) = Dropdown::new(
                        widget_id(condition_seed, 1),
                        control_rect(rect, y),
                        &field_label,
                        &field_labels,
                        Clone::clone,
                    )
                    .suppressed(blocked)
                    .show(ctx)
                    {
                        if let Some(field) = fields.iter().find(|field| field.name == selected) {
                            let mut conditions = transition.conditions.clone();
                            conditions[index] = TransitionCondition::ComponentField {
                                component_type: component_type.clone(),
                                field_name: selected,
                                operator: condition_operand_editor::default_operator(
                                    field.value_type,
                                ),
                                value: condition_operand_editor::default_value(field.value_type),
                            };
                            return Some(ControllerPropertyEdit::TransitionConditions {
                                transition_id: transition.id,
                                value: conditions,
                            });
                        }
                    }
                    y += ROW_HEIGHT + ROW_GAP;
                }

                let field_type = selected_field.map(|field| field.value_type);
                if let Some(field_type) = field_type {
                    let is_boolean = field_type == ConditionFieldType::Bool;
                    if !is_boolean {
                        draw_label(ctx, "Operator", rect.x, y);
                        if let Some(edit) = condition_operand_editor::draw_operator(
                            ctx,
                            ConditionOperandContext {
                                rect,
                                y,
                                transition,
                                condition_index: index,
                                condition_seed,
                                blocked,
                            },
                            *operator,
                            field_type,
                        ) {
                            return Some(edit);
                        }
                        y += ROW_HEIGHT + ROW_GAP;
                    }
                    draw_label(ctx, if is_boolean { "Is" } else { "Value" }, rect.x, y);
                    if let Some(edit) = condition_operand_editor::draw_value(
                        ctx,
                        ConditionOperandContext {
                            rect,
                            y,
                            transition,
                            condition_index: index,
                            condition_seed,
                            blocked,
                        },
                        *operator,
                        value,
                        field_type,
                    ) {
                        return Some(edit);
                    }
                } else {
                    draw_label(ctx, "Select a supported field", rect.x, y);
                }
                y += ROW_HEIGHT + ROW_GAP;
            }
        }
    }
    None
}

struct ComponentConditionContext<'a> {
    transition: &'a AnimationTransition,
    condition_index: usize,
    component_type: &'a str,
    condition_seed: usize,
    blocked: bool,
}

fn draw_component_type(
    ctx: &mut WgpuContext,
    rect: Rect,
    y: f32,
    context: ComponentConditionContext<'_>,
) -> Option<ControllerPropertyEdit> {
    draw_label(ctx, "Component", rect.x, y);
    let components = COMPONENTS
        .iter()
        .filter(|registry| registry.condition_field.is_some() && registry.condition_fields.is_some())
        .map(|registry| registry.type_name.to_owned())
        .collect::<Vec<_>>();
    let current_label = if components.iter().any(|name| name == context.component_type) {
        context.component_type.to_owned()
    } else {
        format!("{} (unsupported)", context.component_type)
    };
    let selected = Dropdown::new(
        widget_id(context.condition_seed, 0),
        control_rect(rect, y),
        &current_label,
        &components,
        Clone::clone,
    )
    .filterable()
    .suppressed(context.blocked)
    .show(ctx)?;
    let registry = COMPONENTS
        .iter()
        .find(|registry| registry.type_name == selected)?;
    let schema = (registry.condition_fields?)();
    let field = schema.first()?;
    let mut conditions = context.transition.conditions.clone();
    conditions[context.condition_index] = TransitionCondition::ComponentField {
        component_type: selected,
        field_name: field.name.to_owned(),
        operator: condition_operand_editor::default_operator(field.value_type),
        value: condition_operand_editor::default_value(field.value_type),
    };
    Some(ControllerPropertyEdit::TransitionConditions {
        transition_id: context.transition.id,
        value: conditions,
    })
}

fn source_allows_clip_finished(
    controller: &AnimationController,
    source: TransitionSource,
) -> bool {
    let TransitionSource::State(state_id) = source else {
        return false;
    };
    controller
        .states
        .iter()
        .find(|state| state.id == state_id)
        .is_some_and(|state| state.playback == ControllerPlayback::Once)
}

fn default_component_condition() -> Option<TransitionCondition> {
    let (component_type, field) = COMPONENTS.iter().find_map(|component| {
        component.condition_field?;
        let schema = (component.condition_fields?)();
        schema
            .first()
            .map(|field| (component.type_name, *field))
    })?;
    Some(TransitionCondition::ComponentField {
        component_type: component_type.to_owned(),
        field_name: field.name.to_owned(),
        operator: condition_operand_editor::default_operator(field.value_type),
        value: condition_operand_editor::default_value(field.value_type),
    })
}

fn condition_fields(component_type: &str) -> &'static [ConditionFieldDescriptor] {
    COMPONENTS
        .iter()
        .find(|registry| registry.type_name == component_type)
        .and_then(|registry| registry.condition_fields)
        .map(|schema| schema())
        .unwrap_or(&[])
}

fn should_show_field_selector(fields: &[ConditionFieldDescriptor], field_name: &str) -> bool {
    fields.len() != 1 || !fields.iter().any(|field| field.name == field_name)
}

fn condition_row_count(condition: &TransitionCondition) -> f32 {
    match condition {
        TransitionCondition::ClipFinished => 2.0,
        TransitionCondition::ComponentField {
            component_type,
            field_name,
            ..
        } => {
            let fields = condition_fields(component_type);
            let selected_field = fields.iter().find(|field| field.name == field_name);
            let selector_rows = if should_show_field_selector(fields, field_name) {
                1.0
            } else {
                0.0
            };
            let operand_rows = match selected_field.map(|field| field.value_type) {
                Some(ConditionFieldType::Bool) => 1.0,
                Some(_) => 2.0,
                None => 1.0,
            };
            2.0 + selector_rows + operand_rows
        }
    }
}

fn centered_action_rect(rect: Rect, y: f32) -> Rect {
    let width = rect.w.min(180.0);
    Rect::new(rect.x + (rect.w - width) / 2.0, y, width, ROW_HEIGHT)
}

fn control_rect(rect: Rect, y: f32) -> Rect {
    let label_width = rect.w * 0.34;
    Rect::new(rect.x + label_width, y, rect.w - label_width, ROW_HEIGHT)
}

fn draw_label(ctx: &mut WgpuContext, label: &str, x: f32, y: f32) {
    ctx.draw_text(
        label,
        x,
        y + LABEL_OFFSET,
        layout::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
}

fn widget_id(seed: usize, suffix: usize) -> WidgetId {
    WidgetId(seed.wrapping_add(suffix))
}
