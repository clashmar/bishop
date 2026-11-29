use super::super::PropertyModule;
use crate::commands::world::ChangeGridSizeCmd;
use crate::editor_global::push_command;
use crate::gui::field_layout::{
    BOTTOM_GUTTER, FIELD_GAP, TOP_PADDING, draw_label, field_rect,
};
use crate::gui::gui_constants::world_grid::{MAX_GRID_SIZE, MIN_GRID_SIZE};
use crate::shared::scene_ui::inspector::InspectorContext;
use bishop::prelude::{Rect, WgpuContext};
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::game::GameCtxMut;
use engine_core::worlds::world::World;
use widgets::{InputCommit, NumberInput, WidgetId};

/// Title for the world grid property module.
pub const WORLD_GRID_MODULE_TITLE: &str = "Grid";

/// Edits the active world's grid size from the world inspector.
#[derive(Default)]
pub struct WorldGridModule {
    input_id: WidgetId,
}

impl WorldGridModule {
    /// Creates a world grid property module.
    pub fn new() -> Self {
        Self::default()
    }
}

impl PropertyModule<World> for WorldGridModule {
    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        world: &mut World,
        _game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) {
        let world_id = world.id;
        let old_grid_size = world.grid_size;
        let y = rect.y + TOP_PADDING;
        draw_label(ctx, "Grid size:", rect, y);
        let (new_grid_size, commit) = NumberInput::new(
            self.input_id,
            field_rect(rect, y),
            old_grid_size,
        )
        .min(MIN_GRID_SIZE)
        .max(MAX_GRID_SIZE)
        .show(ctx);

        if commit == InputCommit::Committed && new_grid_size != old_grid_size {
            push_command(Box::new(ChangeGridSizeCmd::new(
                world_id,
                old_grid_size,
                new_grid_size,
            )));
        }
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .top_padding(TOP_PADDING)
            .rows(1, FIELD_GAP)
            .bottom_gutter(BOTTOM_GUTTER)
    }

    fn title(&self) -> &str {
        WORLD_GRID_MODULE_TITLE
    }
}
