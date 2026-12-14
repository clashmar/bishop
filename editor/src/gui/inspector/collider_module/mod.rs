use crate::gui::inspector::animation_module::frame_edit;
use bishop::prelude::*;
use engine_core::assets::sprite_manager::SpriteManager;
use engine_core::ecs::inspector::factory::ModuleFactoryEntry;
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::ecs::inspector::module::CollapsibleComponentModule;
use engine_core::ecs::{
    Collider, ColliderData, ColliderEditTarget, ColliderShape, CurrentFrame, Ecs, Entity,
    InspectorModule, ShapeDimension, Sprite,
};
use engine_core::game::GameCtxMut;
use engine_core::physics::collider_system;
use engine_core::ui::measure_text;
use strum::IntoEnumIterator;
use widgets::constants::colors;
use widgets::constants::layout as layout_constants;
use widgets::{Button, Dropdown, NumberInput, Rect, Widget, WidgetId};

use crate::editor_assets::assets::{move_icon, refresh_icon};
use crate::gui::inspector::interactable_module::edit::clear_interactable_edit;
use crate::gui::inspector::shape_fields::edit_shape_dimensions;

pub mod edit;
pub(super) mod sync;

#[cfg(test)]
mod tests;

const ROW_H: f32 = layout_constants::INSPECTOR_FIELD_ROW_HEIGHT;
const LABEL_Y_OFFSET: f32 = layout_constants::INSPECTOR_LABEL_BASELINE_OFFSET;
const COLON_GAP: f32 = 8.0;
const NUM_FIELD_W: f32 = 64.0;
const COLUMN_GAP: f32 = 8.0;
const ROW_LABEL_INPUT_GAP: f32 = 10.0;
const EDIT_BTN_SIZE: f32 = 24.0;
const EDIT_BTN_GAP: f32 = 8.0;
const RESET_BTN_GAP: f32 = 4.0;

/// Inspector module for the `Collider` component.
pub struct ColliderModule {
    shape_dropdown_id: WidgetId,
    width_id: WidgetId,
    height_id: WidgetId,
    radius_id: WidgetId,
    capsule_height_id: WidgetId,
    offset_x_id: WidgetId,
    offset_y_id: WidgetId,
    sync_ui: sync::ColliderSyncUi,
    shape_options: Vec<ColliderShape>,
}

impl Default for ColliderModule {
    fn default() -> Self {
        Self {
            shape_dropdown_id: WidgetId::default(),
            width_id: WidgetId::default(),
            height_id: WidgetId::default(),
            radius_id: WidgetId::default(),
            capsule_height_id: WidgetId::default(),
            offset_x_id: WidgetId::default(),
            offset_y_id: WidgetId::default(),
            sync_ui: sync::ColliderSyncUi::default(),
            shape_options: ColliderShape::iter().collect(),
        }
    }
}

impl InspectorModule for ColliderModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(Collider::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        ecs.get::<Collider>(entity).is_some()
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        clear_interactable_edit(entity);
        edit::clear_collider_edit(entity);
        Ecs::remove_component::<Collider>(game_ctx, entity);
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        body_layout()
    }

    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        game_ctx: &mut GameCtxMut,
        entity: Entity,
    ) {
        let edit_mode_active = edit::is_collider_edit_active_for(entity);
        let target = collider_edit_target(entity);
        let mut y = rect.y + layout_constants::WIDGET_SPACING;
        let full_w = rect.w - 2.0 * layout_constants::WIDGET_PADDING;

        let shape_label_w =
            measure_text(ctx, "Shape:", layout_constants::FIELD_TEXT_SIZE_16).width + COLON_GAP;
        let edit_btn_x = rect.x + full_w - EDIT_BTN_SIZE * 2.0 - RESET_BTN_GAP + layout_constants::WIDGET_PADDING;
        let reset_btn_x = edit_btn_x + EDIT_BTN_SIZE + RESET_BTN_GAP;
        let dropdown_w = edit_btn_x
            - rect.x
            - shape_label_w
            - layout_constants::WIDGET_PADDING
            - EDIT_BTN_GAP;

        let reset_btn_rect = Rect::new(
            reset_btn_x,
            y + (ROW_H - EDIT_BTN_SIZE) / 2.0,
            EDIT_BTN_SIZE,
            EDIT_BTN_SIZE,
        );
        let reset_clicked = Button::icon(reset_btn_rect, refresh_icon(), "Reset Collider")
            .suppressed(blocked)
            .show(ctx);
        if reset_clicked {
            let default_collider = default_collider_for_reset(
                game_ctx.ecs,
                game_ctx.sprite_manager,
                entity,
            );
            if let Some(collider) = game_ctx.ecs.get_mut::<Collider>(entity) {
                let mut reset_collider = collider.effective_data_for_target(&target).to_collider();
                reset_collider_to_default(&mut reset_collider, &default_collider);
                let default_data = reset_collider.static_data();
                collider.mutate_target(target, |data| *data = default_data);
            }
            return;
        }

        let Some(collider) = game_ctx.ecs.get::<Collider>(entity) else {
            return;
        };
        let mut target_data: ColliderData = collider.effective_data_for_target(&target);
        let original_target_data = target_data;

        let current_shape_label = target_data.shape.ui_label();

        ctx.draw_text(
            "Shape:",
            rect.x + layout_constants::WIDGET_PADDING,
            y + LABEL_Y_OFFSET,
            layout_constants::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );

        let dropdown_rect = Rect::new(
            rect.x + shape_label_w + layout_constants::WIDGET_PADDING,
            y,
            dropdown_w,
            ROW_H,
        );
        if let Some(selected) = Dropdown::new(
            self.shape_dropdown_id,
            dropdown_rect,
            current_shape_label,
            self.shape_options.as_slice(),
            |shape| shape.ui_label().to_string(),
        )
        .suppressed(blocked)
        .show(ctx)
        {
            target_data.shape = target_data.shape.convert_to(selected);
        }

        let edit_btn_rect = Rect::new(
            edit_btn_x,
            y + (ROW_H - EDIT_BTN_SIZE) / 2.0,
            EDIT_BTN_SIZE,
            EDIT_BTN_SIZE,
        );
        if Button::icon(edit_btn_rect, move_icon(), "Edit Collider")
            .active(edit_mode_active)
            .suppressed(blocked)
            .show(ctx)
        {
            edit::toggle_collider_edit(entity);
        }

        y += ROW_H + layout_constants::WIDGET_SPACING;

        match target_data.shape.dimension_fields() {
            [Some(first), Some(second)] => {
                draw_pair_labels(ctx, first.label, second.label, y, rect);
                let input_rects = pair_input_rects(y, rect);
                edit_shape_dimensions(&mut target_data.shape, |index, field| {
                    let input_rect = if index == 0 {
                        input_rects.0
                    } else {
                        input_rects.1
                    };
                    let id = match field.dimension {
                        ShapeDimension::Width => self.width_id,
                        ShapeDimension::Height => self.height_id,
                        ShapeDimension::Radius => self.radius_id,
                        ShapeDimension::CapsuleHeight => self.capsule_height_id,
                    };
                    NumberInput::new(id, input_rect, field.value)
                        .blocked(blocked)
                        .show(ctx)
                        .0
                });
                y += ROW_H + layout_constants::WIDGET_SPACING;
            }
            [Some(field), None] => {
                draw_single_label(ctx, field.label, y, rect);
                let input_rect = single_input_rect(ctx, field.label, y, rect);
                edit_shape_dimensions(&mut target_data.shape, |_, field| {
                    let id = match field.dimension {
                        ShapeDimension::Width => self.width_id,
                        ShapeDimension::Height => self.height_id,
                        ShapeDimension::Radius => self.radius_id,
                        ShapeDimension::CapsuleHeight => self.capsule_height_id,
                    };
                    NumberInput::new(id, input_rect, field.value)
                        .blocked(blocked)
                        .show(ctx)
                        .0
                });
                y += ROW_H + layout_constants::WIDGET_SPACING;
            }
            [None, None] | [None, Some(_)] => {}
        }

        let axis_layout = axis_row_layout(ctx, "Offset X:", "Y:", y, rect);
        ctx.draw_text(
            "Offset X:",
            rect.x + layout_constants::WIDGET_PADDING,
            y + LABEL_Y_OFFSET,
            layout_constants::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );
        ctx.draw_text(
            "Y:",
            axis_layout.label_b_x,
            y + LABEL_Y_OFFSET,
            layout_constants::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );
        let (new_ox, _) = NumberInput::new(self.offset_x_id, axis_layout.input_a, target_data.offset.x)
            .blocked(blocked)
            .show(ctx);
        let (new_oy, _) = NumberInput::new(self.offset_y_id, axis_layout.input_b, target_data.offset.y)
            .blocked(blocked)
            .show(ctx);
        target_data.offset.x = new_ox;
        target_data.offset.y = new_oy;
        if target_data != original_target_data {
            if let Some(collider) = game_ctx.ecs.get_mut::<Collider>(entity) {
                collider.mutate_target(target, |data| *data = target_data);
            }
        }

        y += ROW_H + layout_constants::WIDGET_SPACING;
        sync::draw_sync_controls(
            ctx,
            &mut self.sync_ui,
            blocked,
            Rect::new(
                rect.x + layout_constants::WIDGET_PADDING,
                y,
                full_w,
                ROW_H,
            ),
            game_ctx,
            entity,
        );
    }
}

pub fn collider_edit_target(entity: Entity) -> ColliderEditTarget {
    let Some(animation_target) = frame_edit::active_target(entity) else {
        return ColliderEditTarget::Static;
    };

    ColliderEditTarget::Frame {
        clip_id: animation_target.clip_id,
        frame: animation_target.frame,
    }
}

pub(super) fn default_collider_for_reset(
    ecs: &Ecs,
    sprite_manager: &mut SpriteManager,
    entity: Entity,
) -> Collider {
    let current_frame_store = ecs.get_store::<CurrentFrame>();
    if let Some(collider) = collider_system::collider_from_animation_component(
        current_frame_store,
        entity,
        sprite_manager,
    ) {
        return collider;
    }

    if let Some(sprite) = ecs.get_store::<Sprite>().get(entity) {
        return collider_system::collider_from_sprite(sprite_manager, sprite.sprite)
            .unwrap_or_default();
    }

    Collider::default()
}

/// Resets a collider to default dimensions while preserving the current shape variant.
pub fn reset_collider_to_default(collider: &mut Collider, default_collider: &Collider) {
    let current_shape = collider.shape;
    collider.shape = default_collider.shape.convert_to(current_shape);
    collider.offset = default_collider.offset;
}

fn body_layout() -> InspectorBodyLayout {
    InspectorBodyLayout::new()
        .top_padding(layout_constants::WIDGET_SPACING)
        .rows(4, layout_constants::WIDGET_SPACING)
}

fn single_input_rect(
    ctx: &WgpuContext,
    label: &str,
    y: f32,
    rect: Rect,
) -> Rect {
    let label_w = measure_text(ctx, label, layout_constants::FIELD_TEXT_SIZE_16).width + COLON_GAP;
    let x = rect.x + layout_constants::WIDGET_PADDING + label_w + ROW_LABEL_INPUT_GAP;
    let width = rect.x + rect.w - layout_constants::WIDGET_PADDING - x;
    Rect::new(x, y, width.max(NUM_FIELD_W), ROW_H)
}

fn pair_input_rects(y: f32, rect: Rect) -> (Rect, Rect) {
    let column_width =
        (rect.w - 2.0 * layout_constants::WIDGET_PADDING - COLUMN_GAP) / 2.0;
    let first_x = rect.x + layout_constants::WIDGET_PADDING + column_width - NUM_FIELD_W;
    let second_base_x = rect.x + layout_constants::WIDGET_PADDING + column_width + COLUMN_GAP;
    let second_x = second_base_x + column_width - NUM_FIELD_W;

    (
        Rect::new(first_x, y, NUM_FIELD_W, ROW_H),
        Rect::new(second_x, y, NUM_FIELD_W, ROW_H),
    )
}

struct AxisRowLayout {
    label_b_x: f32,
    input_a: Rect,
    input_b: Rect,
}

fn axis_row_layout(
    ctx: &WgpuContext,
    label_a: &str,
    label_b: &str,
    y: f32,
    rect: Rect,
) -> AxisRowLayout {
    let label_a_w =
        measure_text(ctx, label_a, layout_constants::FIELD_TEXT_SIZE_16).width + COLON_GAP;
    let label_b_w =
        measure_text(ctx, label_b, layout_constants::FIELD_TEXT_SIZE_16).width + COLON_GAP;
    let input_a_x = rect.x + layout_constants::WIDGET_PADDING + label_a_w + ROW_LABEL_INPUT_GAP;
    let input_a = Rect::new(input_a_x, y, NUM_FIELD_W, ROW_H);
    let label_b_x = input_a.x + input_a.w + COLUMN_GAP;
    let input_b_x = label_b_x + label_b_w + ROW_LABEL_INPUT_GAP;
    let input_b_w = rect.x + rect.w - layout_constants::WIDGET_PADDING - input_b_x;

    AxisRowLayout {
        label_b_x,
        input_a,
        input_b: Rect::new(input_b_x, y, input_b_w.max(NUM_FIELD_W), ROW_H),
    }
}

fn draw_single_label(ctx: &mut WgpuContext, label: &str, y: f32, rect: Rect) {
    ctx.draw_text(
        label,
        rect.x + layout_constants::WIDGET_PADDING,
        y + LABEL_Y_OFFSET,
        layout_constants::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
}

fn draw_pair_labels(
    ctx: &mut WgpuContext,
    label_a: &str,
    label_b: &str,
    y: f32,
    rect: Rect,
) {
    ctx.draw_text(
        label_a,
        rect.x + layout_constants::WIDGET_PADDING,
        y + LABEL_Y_OFFSET,
        layout_constants::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
    ctx.draw_text(
        label_b,
        rect.x + rect.w / 2.0 + COLUMN_GAP / 2.0,
        y + LABEL_Y_OFFSET,
        layout_constants::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
}

inventory::submit! {
    ModuleFactoryEntry {
        type_name: <Collider>::TYPE_NAME,
        title: "Collider",
        tooltip: "Defines the collision shape used by physics and interaction.",
        factory: || Box::new(
            CollapsibleComponentModule::new(
                ColliderModule::default()
            ).with_title("Collider")
        ),
        allowed_for: None,
    }
}
