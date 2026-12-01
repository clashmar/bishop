use super::TilemapEditorMode;
use crate::editor_assets::assets::{delete_icon, edit_icon, select_icon};
use crate::gui::mode_selector::ModeInfo;
use bishop::prelude::{Texture2D, WgpuContext};
use engine_core::controls::Controls;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilemapTool {
    Paint,
    Erase,
    Pick,
}

impl TilemapTool {
    const TILE_TOOLS: [Self; 3] = [Self::Paint, Self::Erase, Self::Pick];
    const EXIT_TOOLS: [Self; 2] = [Self::Paint, Self::Erase];

    pub fn available_in(mode: TilemapEditorMode) -> &'static [Self] {
        match mode {
            TilemapEditorMode::Tiles => &Self::TILE_TOOLS,
            TilemapEditorMode::Exits => &Self::EXIT_TOOLS,
        }
    }

    pub fn is_available_in(self, mode: TilemapEditorMode) -> bool {
        Self::available_in(mode).contains(&self)
    }
}

impl ModeInfo for TilemapTool {
    fn label(&self) -> &'static str {
        match self {
            Self::Paint => "Paint: B",
            Self::Erase => "Erase: X",
            Self::Pick => "Pick: I",
        }
    }

    fn icon(&self) -> &'static Texture2D {
        match self {
            Self::Paint => edit_icon(),
            Self::Erase => delete_icon(),
            Self::Pick => select_icon(),
        }
    }

    fn shortcut(self) -> Option<fn(&WgpuContext) -> bool> {
        match self {
            Self::Paint => Some(Controls::b),
            Self::Erase => Some(Controls::x),
            Self::Pick => Some(Controls::i),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TilemapToolState {
    active_tool: TilemapTool,
}

impl Default for TilemapToolState {
    fn default() -> Self {
        Self {
            active_tool: TilemapTool::Paint,
        }
    }
}

impl TilemapToolState {
    pub(super) fn active_tool(self) -> TilemapTool {
        self.active_tool
    }

    pub(super) fn select(&mut self, tool: TilemapTool, mode: TilemapEditorMode) {
        if !tool.is_available_in(mode) {
            return;
        }

        self.active_tool = tool;
    }

    pub(super) fn set_mode(&mut self, mode: TilemapEditorMode) {
        if !self.active_tool.is_available_in(mode) {
            self.active_tool = TilemapTool::Paint;
        }
    }
}
