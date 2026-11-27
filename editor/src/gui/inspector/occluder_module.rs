use std::cell::Cell;

use bishop::prelude::{Rect, Vec2, WgpuContext};
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, FIELD_HEIGHT, TOP_PADDING, draw_label, field_rect,
};
use engine_core::ecs::inspector::factory::ModuleFactoryEntry;
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::ecs::inspector::module::{CollapsibleComponentModule, InspectorModule};
use engine_core::ecs::{
    Ecs, Entity, Occluder, OccluderShape, OccluderSource, PointLightLayerScope,
};
use engine_core::game::GameCtxMut;
use widgets::{Dropdown, NumberInput, Widget, WidgetId};

/// Title for the occluder inspector module.
pub const OCCLUDER_MODULE_TITLE: &str = "Occluder";

const SOURCE_OPTIONS: [OccluderSource; 2] = [
    OccluderSource::DisplayedVisualAlpha,
    OccluderSource::Geometry {
        shape: OccluderShape::Box {
            width: 16.0,
            height: 16.0,
        },
        offset: Vec2::ZERO,
    },
];
const SHAPE_OPTIONS: [OccluderShape; 3] = [
    OccluderShape::Box {
        width: 16.0,
        height: 16.0,
    },
    OccluderShape::Circle { radius: 8.0 },
    OccluderShape::Capsule {
        radius: 4.0,
        height: 8.0,
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct VisibleControls {
    geometry: bool,
    dimension_rows: usize,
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
        self.controls.set(visible_controls(occluder.source));
        true
    }

    fn removable(&self) -> bool {
        true
    }

    fn remove(&mut self, game_ctx: &mut GameCtxMut, entity: Entity) {
        Ecs::remove_component::<Occluder>(game_ctx, entity);
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        let controls = self.controls.get();
        let rows = 2 + usize::from(controls.geometry) * (1 + controls.dimension_rows + 2);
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
        let Some(occluder) = game_ctx.ecs.get_mut::<Occluder>(entity) else {
            return;
        };

        let mut y = rect.y + TOP_PADDING;
        draw_label(ctx, "Source:", rect, y);
        if let Some(source) = Dropdown::new(
            self.source_id,
            field_rect(rect, y),
            source_label(occluder.source),
            &SOURCE_OPTIONS,
            |source| source_label(*source).to_string(),
        )
        .suppressed(blocked)
        .show(ctx)
        {
            occluder.source = source;
            self.controls.set(visible_controls(source));
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        draw_label(ctx, "Layer Scope:", rect, y);
        if let Some(scope) = Dropdown::new(
            self.layer_scope_id,
            field_rect(rect, y),
            &occluder.layer_scope.to_string(),
            &PointLightLayerScope::ALL,
            |scope| scope.to_string(),
        )
        .suppressed(blocked)
        .show(ctx)
        {
            occluder.layer_scope = scope;
        }
        y += FIELD_HEIGHT + FIELD_GAP;

        if let OccluderSource::Geometry { shape, offset } = &mut occluder.source {
            draw_label(ctx, "Shape:", rect, y);
            if let Some(selected_shape) = Dropdown::new(
                self.shape_id,
                field_rect(rect, y),
                shape_label(*shape),
                &SHAPE_OPTIONS,
                |shape| shape_label(*shape).to_string(),
            )
            .suppressed(blocked)
            .show(ctx)
            {
                *shape = selected_shape;
            }
            y += FIELD_HEIGHT + FIELD_GAP;

            match shape {
                OccluderShape::Box { width, height } => {
                    *width = draw_number(
                        ctx,
                        blocked,
                        rect,
                        y,
                        "Width:",
                        self.width_id,
                        *width,
                        Some(0.001),
                    );
                    y += FIELD_HEIGHT + FIELD_GAP;
                    *height = draw_number(
                        ctx,
                        blocked,
                        rect,
                        y,
                        "Height:",
                        self.height_id,
                        *height,
                        Some(0.001),
                    );
                    y += FIELD_HEIGHT + FIELD_GAP;
                }
                OccluderShape::Circle { radius } => {
                    *radius = draw_number(
                        ctx,
                        blocked,
                        rect,
                        y,
                        "Radius:",
                        self.radius_id,
                        *radius,
                        Some(0.001),
                    );
                    y += FIELD_HEIGHT + FIELD_GAP;
                }
                OccluderShape::Capsule { radius, height } => {
                    *radius = draw_number(
                        ctx,
                        blocked,
                        rect,
                        y,
                        "Radius:",
                        self.radius_id,
                        *radius,
                        Some(0.001),
                    );
                    y += FIELD_HEIGHT + FIELD_GAP;
                    *height = draw_number(
                        ctx,
                        blocked,
                        rect,
                        y,
                        "Height:",
                        self.capsule_height_id,
                        *height,
                        Some(0.001),
                    );
                    y += FIELD_HEIGHT + FIELD_GAP;
                }
            }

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

fn visible_controls(source: OccluderSource) -> VisibleControls {
    match source {
        OccluderSource::DisplayedVisualAlpha => VisibleControls::default(),
        OccluderSource::Geometry { shape, .. } => VisibleControls {
            geometry: true,
            dimension_rows: match shape {
                OccluderShape::Circle { .. } => 1,
                OccluderShape::Box { .. } | OccluderShape::Capsule { .. } => 2,
            },
        },
    }
}

fn source_label(source: OccluderSource) -> &'static str {
    match source {
        OccluderSource::DisplayedVisualAlpha => "Displayed Visual Alpha",
        OccluderSource::Geometry { .. } => "Geometry",
    }
}

fn shape_label(shape: OccluderShape) -> &'static str {
    match shape {
        OccluderShape::Box { .. } => "Box",
        OccluderShape::Circle { .. } => "Circle",
        OccluderShape::Capsule { .. } => "Capsule",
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
