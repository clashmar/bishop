use super::TilemapEditorMode;
use crate::commands::room::TilePlacementChange;
use crate::editor_assets::assets::{delete_icon, edit_icon, select_icon};
use crate::gui::mode_selector::ModeInfo;
use bishop::prelude::{Texture2D, WgpuContext};
use engine_core::controls::Controls;
use engine_core::ecs::{Ecs, TilePlacement};
use engine_core::tiles::TileDefId;
use engine_core::worlds::{Exit, RoomId, RoomLayer};
use std::collections::HashSet;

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
    last_edit_tool: TilemapTool,
}

impl Default for TilemapToolState {
    fn default() -> Self {
        Self {
            active_tool: TilemapTool::Paint,
            last_edit_tool: TilemapTool::Paint,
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

        if matches!(tool, TilemapTool::Paint | TilemapTool::Erase) {
            self.last_edit_tool = tool;
        }
        self.active_tool = tool;
    }

    pub(super) fn set_mode(&mut self, mode: TilemapEditorMode) {
        if !self.active_tool.is_available_in(mode) {
            self.active_tool = TilemapTool::Paint;
            self.last_edit_tool = TilemapTool::Paint;
        }
    }

    pub(super) fn complete_pick(&mut self, picked_tile: Option<TileDefId>) -> Option<TileDefId> {
        if picked_tile.is_some() {
            self.active_tool = self.last_edit_tool;
        }
        picked_tile
    }
}

#[derive(Debug)]
pub(super) struct TileStrokeState {
    room_id: RoomId,
    layer: RoomLayer,
    tool: TilemapTool,
    brush: Option<TileDefId>,
    changes: Vec<TilePlacementChange>,
    visited: HashSet<(usize, usize)>,
    last_cell: Option<(usize, usize)>,
}

impl TileStrokeState {
    pub(super) fn new(
        room_id: RoomId,
        layer: RoomLayer,
        tool: TilemapTool,
        brush: Option<TileDefId>,
    ) -> Option<Self> {
        match tool {
            TilemapTool::Paint if brush.is_none() => return None,
            TilemapTool::Paint | TilemapTool::Erase => {}
            TilemapTool::Pick => return None,
        }

        Some(Self {
            room_id,
            layer,
            tool,
            brush,
            changes: Vec::new(),
            visited: HashSet::new(),
            last_cell: None,
        })
    }

    pub(super) fn room_id(&self) -> RoomId {
        self.room_id
    }

    pub(super) fn layer(&self) -> RoomLayer {
        self.layer
    }

    pub(super) fn tool(&self) -> TilemapTool {
        self.tool
    }

    pub(super) fn preview_changes(&self) -> &[TilePlacementChange] {
        &self.changes
    }

    pub(super) fn sample(
        &mut self,
        cell: (usize, usize),
        mut placement_at: impl FnMut((usize, usize)) -> Option<TilePlacement>,
    ) {
        let path = self
            .last_cell
            .map_or_else(|| vec![cell], |last| rasterize_grid_line(last, cell));

        for cell in path {
            if !self.visited.insert(cell) {
                continue;
            }

            let before = placement_at(cell);
            let after = match self.tool {
                TilemapTool::Paint => self
                    .brush
                    .map(|brush| TilePlacement::new(brush, cell.0, cell.1)),
                TilemapTool::Erase => None,
                TilemapTool::Pick => unreachable!("Pick does not create a tile stroke"),
            };
            self.changes.push(TilePlacementChange {
                cell,
                before,
                after,
            });
        }

        self.last_cell = Some(cell);
    }

    pub(super) fn break_path(&mut self) {
        self.last_cell = None;
    }

    pub(super) fn finish(self) -> (RoomId, RoomLayer, Vec<TilePlacementChange>) {
        let changes = self
            .changes
            .into_iter()
            .filter(|change| change.before != change.after)
            .collect();
        (self.room_id, self.layer, changes)
    }
}

pub(super) fn can_start_tile_stroke(
    mouse_pressed: bool,
    ui_was_clicked: bool,
    mouse_over_ui: bool,
) -> bool {
    mouse_pressed && !ui_was_clicked && !mouse_over_ui
}

pub(super) fn should_show_tile_brush_preview(
    mode: TilemapEditorMode,
    tool: TilemapTool,
) -> bool {
    matches!(mode, TilemapEditorMode::Tiles) && tool != TilemapTool::Pick
}

pub(super) fn pick_tile_at(
    tool_state: &mut TilemapToolState,
    ecs: &Ecs,
    room_id: RoomId,
    layer: RoomLayer,
    cell: (usize, usize),
) -> Option<TileDefId> {
    if tool_state.active_tool() != TilemapTool::Pick {
        return None;
    }

    let picked_tile = ecs
        .tile_placement_at(room_id, layer, cell.0, cell.1)
        .map(|placement| placement.definition);
    tool_state.complete_pick(picked_tile)
}

pub(super) fn edit_room_exits(
    current_exits: &[Exit],
    target_exit: Exit,
    tool: TilemapTool,
) -> Option<Vec<Exit>> {
    let mut exits = current_exits.to_vec();
    match tool {
        TilemapTool::Paint => upsert_exit(&mut exits, target_exit),
        TilemapTool::Erase => exits.retain(|exit| {
            exit.position != target_exit.position || exit.layer != target_exit.layer
        }),
        TilemapTool::Pick => return None,
    }

    (exits.as_slice() != current_exits).then_some(exits)
}

pub(super) fn should_edit_exit_with_left_press(tool: TilemapTool, left_pressed: bool) -> bool {
    left_pressed && matches!(tool, TilemapTool::Paint | TilemapTool::Erase)
}

fn upsert_exit(exits: &mut Vec<Exit>, new_exit: Exit) {
    exits.retain(|exit| !(exit.position == new_exit.position && exit.layer == new_exit.layer));
    exits.push(new_exit);
}

fn rasterize_grid_line(
    start: (usize, usize),
    end: (usize, usize),
) -> Vec<(usize, usize)> {
    let (mut x, mut y) = (start.0 as i32, start.1 as i32);
    let (end_x, end_y) = (end.0 as i32, end.1 as i32);
    let dx = (end_x - x).abs();
    let sx = if x < end_x { 1 } else { -1 };
    let dy = -(end_y - y).abs();
    let sy = if y < end_y { 1 } else { -1 };
    let mut error = dx + dy;
    let mut cells = Vec::new();

    loop {
        cells.push((x as usize, y as usize));
        if x == end_x && y == end_y {
            break;
        }

        let doubled_error = 2 * error;
        if doubled_error >= dy {
            error += dy;
            x += sx;
        }
        if doubled_error <= dx {
            error += dx;
            y += sy;
        }
    }

    cells
}
