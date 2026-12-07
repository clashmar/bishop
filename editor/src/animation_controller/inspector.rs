use crate::gui::gui_constants;
use crate::shared::scene_ui::inspector::{InspectorContent, InspectorContext, InspectorOutput};
use bishop::prelude::{Rect, WgpuContext};
use engine_core::game::GameCtxMut;

/// Properties shown in the shared inspector for an open animation controller.
pub struct AnimationControllerProperties;

impl AnimationControllerProperties {
    /// Creates the animation-controller properties pane.
    pub fn new() -> Self {
        Self
    }
}

impl InspectorContent for AnimationControllerProperties {
    fn header_height(&self) -> f32 {
        gui_constants::inspector::HEADER_HEIGHT
    }

    fn draw_modules(
        &mut self,
        _ctx: &mut WgpuContext,
        _rect: Rect,
        _blocked: bool,
        _game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> InspectorOutput {
        InspectorOutput::default()
    }

    fn total_content_height(
        &self,
        _game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> f32 {
        0.0
    }
}
