use crate::animation_controller::property_edit::ControllerPropertyEdit;
use bishop::prelude::{Rect, WgpuContext};
use engine_core::animation::controller::{
    AnimationTransition, ComparisonOperator, ConditionValue, TransitionCondition,
};
use engine_core::ecs::reflect_field::ConditionFieldType;
use widgets::{Dropdown, InputCommit, NumberInput, TextInput, Widget, WidgetId};

const ROW_HEIGHT: f32 = 30.0;

pub(crate) struct ConditionOperandContext<'a> {
    pub(crate) rect: Rect,
    pub(crate) y: f32,
    pub(crate) transition: &'a AnimationTransition,
    pub(crate) condition_index: usize,
    pub(crate) condition_seed: usize,
    pub(crate) blocked: bool,
}

pub(crate) fn draw_operator(
    ctx: &mut WgpuContext,
    context: ConditionOperandContext<'_>,
    current: ComparisonOperator,
    field_type: ConditionFieldType,
) -> Option<ControllerPropertyEdit> {
    let options = operators(field_type);
    let labels = options
        .iter()
        .map(|operator| operator_label(*operator).to_owned())
        .collect::<Vec<_>>();
    let selected_label = operator_label(current);
    let selected = Dropdown::new(
        widget_id(context.condition_seed, 2),
        control_rect(context.rect, context.y),
        selected_label,
        &labels,
        Clone::clone,
    )
    .suppressed(context.blocked)
    .show(ctx)?;
    let operator = options
        .iter()
        .find(|operator| operator_label(**operator) == selected)
        .copied()?;
    Some(ControllerPropertyEdit::ConditionOperand {
        transition_id: context.transition.id,
        condition_index: context.condition_index,
        operator,
        value: transition_condition_value(context.transition, context.condition_index)?,
    })
}

pub(crate) fn draw_value(
    ctx: &mut WgpuContext,
    context: ConditionOperandContext<'_>,
    operator: ComparisonOperator,
    current: &ConditionValue,
    field_type: ConditionFieldType,
) -> Option<ControllerPropertyEdit> {
    let value_rect = control_rect(context.rect, context.y);
    let (operator, edit_value) = match field_type {
        ConditionFieldType::Bool => {
            let options = [false, true];
            let current_bool = match current {
                ConditionValue::Bool(value) if operator == ComparisonOperator::NotEq => !*value,
                ConditionValue::Bool(value) => *value,
                _ => false,
            };
            Dropdown::new(
                widget_id(context.condition_seed, 3),
                value_rect,
                if current_bool { "True" } else { "False" },
                &options,
                |value| if *value { "True".to_owned() } else { "False".to_owned() },
            )
            .suppressed(context.blocked)
            .show(ctx)
            .map(|value| (ComparisonOperator::Eq, ConditionValue::Bool(value)))
        }
        ConditionFieldType::I32 => {
            let current_int = match current {
                ConditionValue::I32(value) => *value,
                _ => 0,
            };
            let (value, commit) = NumberInput::new(
                widget_id(context.condition_seed, 4),
                value_rect,
                current_int,
            )
            .blocked(context.blocked)
            .show(ctx);
            matches!(commit, InputCommit::Committed)
                .then_some((operator, ConditionValue::I32(value)))
        }
        ConditionFieldType::F32 => {
            let current_float = match current {
                ConditionValue::F32(value) => *value,
                _ => 0.0,
            };
            let (value, commit) = NumberInput::new(
                widget_id(context.condition_seed, 5),
                value_rect,
                current_float,
            )
            .blocked(context.blocked)
            .show(ctx);
            matches!(commit, InputCommit::Committed)
                .then_some((operator, ConditionValue::F32(value)))
        }
        ConditionFieldType::String => {
            let current_string = match current {
                ConditionValue::String(value) => value.clone(),
                _ => String::new(),
            };
            let (value, commit) = TextInput::new(
                widget_id(context.condition_seed, 6),
                value_rect,
                &current_string,
            )
            .blocked(context.blocked)
            .show(ctx);
            matches!(commit, InputCommit::Committed)
                .then_some((operator, ConditionValue::String(value)))
        }
        ConditionFieldType::Enum {
            serialized_variants,
            ..
        } => {
            let options = serialized_variants
                .iter()
                .map(|variant| (*variant).to_owned())
                .collect::<Vec<_>>();
            let current_variant = match current {
                ConditionValue::EnumVariant(value) if options.contains(value) => value.clone(),
                _ => options.first().cloned().unwrap_or_default(),
            };
            Dropdown::new(
                widget_id(context.condition_seed, 7),
                value_rect,
                &current_variant,
                &options,
                Clone::clone,
            )
            .suppressed(context.blocked)
            .show(ctx)
            .map(|value| (operator, ConditionValue::EnumVariant(value)))
        }
    }?;

    Some(ControllerPropertyEdit::ConditionOperand {
        transition_id: context.transition.id,
        condition_index: context.condition_index,
        operator,
        value: edit_value,
    })
}

pub(crate) fn default_operator(field_type: ConditionFieldType) -> ComparisonOperator {
    match field_type {
        ConditionFieldType::Bool | ConditionFieldType::String | ConditionFieldType::Enum { .. } => {
            ComparisonOperator::Eq
        }
        ConditionFieldType::I32 | ConditionFieldType::F32 => ComparisonOperator::Greater,
    }
}

pub(crate) fn default_value(field_type: ConditionFieldType) -> ConditionValue {
    match field_type {
        ConditionFieldType::Bool => ConditionValue::Bool(false),
        ConditionFieldType::I32 => ConditionValue::I32(0),
        ConditionFieldType::F32 => ConditionValue::F32(0.0),
        ConditionFieldType::String => ConditionValue::String(String::new()),
        ConditionFieldType::Enum {
            serialized_variants,
            ..
        } => ConditionValue::EnumVariant(
            serialized_variants.first().copied().unwrap_or_default().to_owned(),
        ),
    }
}

fn operators(field_type: ConditionFieldType) -> Vec<ComparisonOperator> {
    match field_type {
        ConditionFieldType::Bool | ConditionFieldType::String | ConditionFieldType::Enum { .. } => {
            vec![ComparisonOperator::Eq, ComparisonOperator::NotEq]
        }
        ConditionFieldType::I32 | ConditionFieldType::F32 => vec![
            ComparisonOperator::Eq,
            ComparisonOperator::NotEq,
            ComparisonOperator::Less,
            ComparisonOperator::LessOrEqual,
            ComparisonOperator::Greater,
            ComparisonOperator::GreaterOrEqual,
        ],
    }
}

fn operator_label(operator: ComparisonOperator) -> &'static str {
    match operator {
        ComparisonOperator::Eq => "Equals",
        ComparisonOperator::NotEq => "Does not equal",
        ComparisonOperator::Less => "Less than",
        ComparisonOperator::LessOrEqual => "Less or equal",
        ComparisonOperator::Greater => "Greater than",
        ComparisonOperator::GreaterOrEqual => "Greater or equal",
    }
}

fn transition_condition_value(
    transition: &AnimationTransition,
    condition_index: usize,
) -> Option<ConditionValue> {
    let TransitionCondition::ComponentField { value, .. } = transition.conditions.get(condition_index)? else {
        return None;
    };
    Some(value.clone())
}

fn control_rect(rect: Rect, y: f32) -> Rect {
    let label_width = rect.w * 0.34;
    Rect::new(rect.x + label_width, y, rect.w - label_width, ROW_HEIGHT)
}

fn widget_id(seed: usize, suffix: usize) -> WidgetId {
    WidgetId(seed.wrapping_add(suffix))
}
