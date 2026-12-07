use std::cell::Cell;

use bishop::prelude::{Rect, Vec2, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, LABEL_WIDTH, TOP_PADDING, draw_label, field_rect,
    field_rect_with_label_width,
};
use engine_core::ecs::inspector::factory::ModuleFactoryEntry;
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::ecs::inspector::module::{CollapsibleComponentModule, InspectorModule};
use engine_core::ecs::{
    Collider, Ecs, Entity, Occluder, OccluderSource, LightingLayerScope, Shape2D,
    ShapeDimension, TilePlacement,
};
use engine_core::game::GameCtxMut;
use widgets::{
    Button, Checkbox, Dropdown, NumberInput, Slider, SliderState, Widget, WidgetId,
    constants::layout,
};

use crate::editor_assets::assets::{move_icon, refresh_icon};
use crate::gui::inspector::collider_module::default_collider_for_reset;
use self::edit::{
    clear_occluder_edit,
    is_occluder_edit_active_for,
    toggle_occluder_edit,
};
use crate::gui::inspector::shape_fields::edit_shape_dimensions;

pub mod edit;

/// Title for the occluder inspector module.
pub const OCCLUDER_MODULE_TITLE: &str = "Occluder";

const SOURCE_OPTIONS: [OccluderSource; 2] = [
    OccluderSource::DisplayedVisualAlpha,
    OccluderSource::Geometry {
        shape: Shape2D::Aabb {
            width: 16.0,
            height: 16.0,
        },
        offset: Vec2::ZERO,
    },
];
const TILE_SOURCE_OPTIONS: [OccluderSource; 1] = [OccluderSource::TileCell];
const SCOPE_LABEL_WIDTH: f32 = LABEL_WIDTH + 16.0;
const SHAPE_OPTIONS: [Shape2D; 3] = [
    Shape2D::Aabb {
        width: 16.0,
        height: 16.0,
    },
    Shape2D::Circle { radius: 8.0 },
    Shape2D::Capsule {
        radius: 4.0,
        height: 8.0,
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct VisibleControls {
    geometry: bool,
    dimension_rows: usize,
    self_shadow: bool,
}

/// Edits authored point-light occlusion settings for one entity.
#[derive(Default)]
pub struct OccluderModule {
    source_id: WidgetId,
    layer_scope_id: WidgetId,
    shape_id: WidgetId,
    width_id: WidgetId,
    height_id: WidgetId,
    radius_id: WidgetId,
    capsule_height_id: WidgetId,
    offset_x_id: WidgetId,
    offset_y_id: WidgetId,
    occlusion_id: WidgetId,
    controls: Cell<VisibleControls>,
}

impl InspectorModule for OccluderModule {
    fn undo_component_type(&self) -> Option<&'static str> {
        Some(Occluder::TYPE_NAME)
    }

    fn visible(&self, ecs: &Ecs, entity: Entity) -> bool {
        let Some(occluder) = ecs.get::<Occluder>(entity) else {
            self.controls.set(VisibleControls::default());
            return false;
        };
        let is_tile_placement = ecs.has::<TilePlacement>(entity);
        self.controls
            .set(visible_controls(occluder.source, is_tile_placement));
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        clear_occluder_edit(entity);
        Ecs::remove_component::<Occluder>(game_ctx, entity);
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        let controls = self.controls.get();
        let rows = 3
            + usize::from(controls.self_shadow)
            + usize::from(controls.geometry) * (1 + controls.dimension_rows + 2);
        InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(rows, FIELD_GAP)
            .bottom_gutter(BOTTOM_GUTTER)
    }

    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        blocked: bool,
        rect: Rect,
        game_ctx: &mut GameCtxMut,
        entity: Entity,
    ) {
        let is_tile_placement = game_ctx.ecs.has::<TilePlacement>(entity);
        let Some(current_occluder) = game_ctx.ecs.get::<Occluder>(entity).copied() else {
            return;
        };

        let source_y = rect.y + TOP_PADDING;
        draw_label(ctx, "Source:", rect, source_y);
        if let Some(source) = Dropdown::new(
            self.source_id,
            field_rect(rect, source_y),
            source_label(current_occluder.source),
            source_options(is_tile_placement),
            |source| source_label(*source).to_string(),
        )
        .suppressed(blocked)
        .show(ctx)
        {
            if matches!(source, OccluderSource::Geometry { .. }) {
                let default_collider = default_collider_for_reset(
                    game_ctx.ecs,
                    game_ctx.sprite_manager,
                    entity,
                );
                if let Some(occluder) = game_ctx.ecs.get_mut::<Occluder>(entity) {
                    set_geometry_source_to_default(occluder, &default_collider);
                }
            } else {
                if let Some(occluder) = game_ctx.ecs.get_mut::<Occluder>(entity) {
                    occluder.source = source;
                }
                clear_occluder_edit(entity);
            }
            self.controls.set(visible_controls(source, is_tile_placement));
        }

        let Some(current_occluder) = game_ctx.ecs.get::<Occluder>(entity).copied() else {
            return;
        };
        if let OccluderSource::Geometry { .. } = current_occluder.source {
            let shape_y = rect.y + TOP_PADDING + 2.0 * (FIELD_HEIGHT + FIELD_GAP);
            let (_, edit_rect, reset_rect) = shape_row_rects(rect, shape_y);

            if Button::icon(edit_rect, move_icon(), "Edit Occluder Geometry")
                .active(is_occluder_edit_active_for(entity))
                .suppressed(blocked)
                .show(ctx)
            {
                toggle_occluder_edit(entity);
            }

            if Button::icon(reset_rect, refresh_icon(), "Reset Occluder Geometry")
                .suppressed(blocked)
                .show(ctx)
            {
                let default_collider = default_collider_for_reset(
                    game_ctx.ecs,
                    game_ctx.sprite_manager,
                    entity,
                );
                if let Some(occluder) = game_ctx.ecs.get_mut::<Occluder>(entity) {
                    reset_occluder_to_default(occluder, &default_collider);
                }
            }
        }

        let Some(occluder) = game_ctx.ecs.get_mut::<Occluder>(entity) else {
            return;
        };
        let mut y = rect.y + TOP_PADDING + FIELD_HEIGHT + FIELD_GAP;
        draw_label(ctx, "Layer Scope:", rect, y);
        if let Some(scope) = Dropdown::new(
            self.layer_scope_id,
            field_rect_with_label_width(rect, y, SCOPE_LABEL_WIDTH),
            &occluder.layer_scope.to_string(),
            &LightingLayerScope::ALL,
            |scope| scope.to_string(),
        )
        .suppressed(blocked)
        .show(ctx)
        {
            occluder.layer_scope = scope;
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Occlusion:", rect, y);
        let (occlusion, occlusion_state) = Slider::new(
            self.occlusion_id,
            field_rect(rect, y),
            0.0,
            1.0,
            occluder.occlusion,
        )
        .blocked(blocked)
        .show(ctx);
        if !blocked && !matches!(occlusion_state, SliderState::Unchanged) {
            occluder.occlusion = occlusion.clamp(0.0, 1.0);
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        if self.controls.get().self_shadow {
            draw_label(ctx, "Self Shadow:", rect, y);
            let mut self_shadow = occluder.self_shadow;
            let checkbox_rect = Rect::new(
                rect.x + LABEL_WIDTH,
                y + (FIELD_HEIGHT - layout::DEFAULT_CHECKBOX_DIMS) * 0.5,
                layout::DEFAULT_CHECKBOX_DIMS,
                layout::DEFAULT_CHECKBOX_DIMS,
            );
            if Checkbox::new(checkbox_rect, &mut self_shadow)
                .blocked(blocked)
                .show(ctx)
            {
                occluder.self_shadow = self_shadow;
            }
            y += FIELD_HEIGHT + FIELD_GAP;
        }

        if let OccluderSource::Geometry { shape, offset } = &mut occluder.source {
            draw_label(ctx, "Shape:", rect, y);
            let (shape_rect, _, _) = shape_row_rects(rect, y);
            if let Some(selected_shape) = Dropdown::new(
                self.shape_id,
                shape_rect,
                shape.ui_label(),
                &SHAPE_OPTIONS,
                |shape| shape.ui_label().to_string(),
            )
            .suppressed(blocked)
            .show(ctx)
            {
                *shape = shape.convert_to(selected_shape);
            }
            y += FIELD_HEIGHT + FIELD_GAP;

            edit_shape_dimensions(shape, |_, field| {
                let id = match field.dimension {
                    ShapeDimension::Width => self.width_id,
                    ShapeDimension::Height => self.height_id,
                    ShapeDimension::Radius => self.radius_id,
                    ShapeDimension::CapsuleHeight => self.capsule_height_id,
                };
                let value = draw_number(
                    ctx,
                    blocked,
                    rect,
                    y,
                    field.label,
                    id,
                    field.value,
                    Some(0.001),
                );
                y += FIELD_HEIGHT + FIELD_GAP;
                value
            });

            *offset = Vec2::new(
                draw_number(ctx, blocked, rect, y, "Offset X:", self.offset_x_id, offset.x, None),
                draw_number(
                    ctx,
                    blocked,
                    rect,
                    y + FIELD_HEIGHT + FIELD_GAP,
                    "Offset Y:",
                    self.offset_y_id,
                    offset.y,
                    None,
                ),
            );
        }
    }
}

fn shape_row_rects(rect: Rect, y: f32) -> (Rect, Rect, Rect) {
    let mut shape_rect = field_rect(rect, y);
    let reset_rect = Rect::new(
        shape_rect.x + shape_rect.w - FIELD_HEIGHT,
        y,
        FIELD_HEIGHT,
        FIELD_HEIGHT,
    );
    let edit_rect = Rect::new(
        reset_rect.x - FIELD_GAP - FIELD_HEIGHT,
        y,
        FIELD_HEIGHT,
        FIELD_HEIGHT,
    );
    shape_rect.w = (edit_rect.x - FIELD_GAP - shape_rect.x).max(FIELD_HEIGHT);
    (shape_rect, edit_rect, reset_rect)
}

fn set_geometry_source_to_default(occluder: &mut Occluder, default_collider: &Collider) {
    let shape = match occluder.source {
        OccluderSource::Geometry { shape, .. } => shape,
        _ => Shape2D::default(),
    };
    occluder.source = OccluderSource::Geometry {
        shape,
        offset: Vec2::ZERO,
    };
    reset_occluder_to_default(occluder, default_collider);
}

/// Resets geometry dimensions from the current visual while retaining its shape variant.
pub fn reset_occluder_to_default(occluder: &mut Occluder, default_collider: &Collider) {
    let OccluderSource::Geometry { shape, .. } = occluder.source else {
        return;
    };
    occluder.source = OccluderSource::Geometry {
        shape: default_collider.shape.convert_to(shape),
        offset: default_collider.offset,
    };
}

fn source_options(is_tile_placement: bool) -> &'static [OccluderSource] {
    if is_tile_placement {
        &TILE_SOURCE_OPTIONS
    } else {
        &SOURCE_OPTIONS
    }
}

fn visible_controls(source: OccluderSource, is_tile_placement: bool) -> VisibleControls {
    if is_tile_placement {
        return VisibleControls::default();
    }

    match source {
        OccluderSource::DisplayedVisualAlpha => VisibleControls {
            self_shadow: true,
            ..VisibleControls::default()
        },
        OccluderSource::TileCell => VisibleControls::default(),
        OccluderSource::Geometry { shape, .. } => VisibleControls {
            geometry: true,
            dimension_rows: shape.dimension_fields().iter().flatten().count(),
            self_shadow: false,
        },
    }
}

fn source_label(source: OccluderSource) -> &'static str {
    match source {
        OccluderSource::DisplayedVisualAlpha => "Displayed Visual Alpha",
        OccluderSource::Geometry { .. } => "Geometry",
        OccluderSource::TileCell => "Tile Cell",
    }
}

fn draw_number(
    ctx: &mut WgpuContext,
    blocked: bool,
    rect: Rect,
    y: f32,
    label: &str,
    id: WidgetId,
    current: f32,
    minimum: Option<f32>,
) -> f32 {
    draw_label(ctx, label, rect, y);
    let mut input = NumberInput::new(id, field_rect(rect, y), current).blocked(blocked);
    if let Some(minimum) = minimum {
        input = input.min(minimum);
    }
    let (value, _) = input.show(ctx);
    value
}

#[cfg(test)]
mod tests;

inventory::submit! {
    ModuleFactoryEntry {
        type_name: Occluder::TYPE_NAME,
        title: OCCLUDER_MODULE_TITLE,
        tooltip: "Configures the light-blocking source, geometry, and layer scope.",
        factory: || Box::new(
            CollapsibleComponentModule::new(OccluderModule::default())
                .with_title(OCCLUDER_MODULE_TITLE)
        ),
        allowed_for: None,
    }
}
