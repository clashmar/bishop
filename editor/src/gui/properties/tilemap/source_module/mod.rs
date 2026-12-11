#[cfg(test)]
mod tests;

use crate::commands::tilemap::{
    ImportAsepriteTilesetCmd, RefreshAsepriteTilesetCmd, TileSetRefreshChoice,
};
use crate::editor_global::{push_command, push_toast};
use crate::gui::properties::PropertyModule;
use crate::shared::scene_ui::inspector::InspectorContext;
use crate::storage::resource_open::open_file_with_default;
use crate::tilemap::aseprite_import::grid_sheet::{
    GridSheetExport, prepare_grid_sheet,
};
use crate::tilemap::aseprite_import::refresh::{
    TileSetRefreshPreview, preview_source_refresh,
};
use bishop::prelude::*;
use engine_core::assets::AssetKey;
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::game::GameCtxMut;
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::storage::resource_manifest::ResourceKey;
use engine_core::tiles::{GridCell, TileDefId, TileGrid, TileRegion, TileSet, TileSetId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::fs;
use widgets::constants::{colors, layout};
use widgets::{Button, Dropdown, Widget, WidgetId};

const BUTTON_HEIGHT: f32 = layout::DEFAULT_FIELD_HEIGHT;
const ACTION_BUTTON_WIDTH: f32 = 104.0;
const ROW_GAP: f32 = layout::WIDGET_SPACING;
const IMPORT_BUTTON_WIDTH: f32 = 92.0;
const GRID_FIELD_IDS: [WidgetId; 6] = [
    WidgetId(0x4153_4501),
    WidgetId(0x4153_4502),
    WidgetId(0x4153_4503),
    WidgetId(0x4153_4504),
    WidgetId(0x4153_4505),
    WidgetId(0x4153_4506),
];
const GRID_ROW_HEIGHT: f32 = 46.0;
const REFRESH_CHOICE_WIDGET_BASE: usize = 0x4153_4500;
const APPLY_REFRESH_WIDGET: WidgetId = WidgetId(0x4153_45f0);
const CANCEL_REFRESH_WIDGET: WidgetId = WidgetId(0x4153_45f1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SourceControlAvailability {
    import: bool,
    open_source: bool,
    refresh_tiles: bool,
}

fn source_control_availability(is_source_linked: bool) -> SourceControlAvailability {
    SourceControlAvailability {
        import: true,
        open_source: is_source_linked,
        refresh_tiles: is_source_linked,
    }
}

fn source_path_label(source: &engine_core::tiles::TileSetSource) -> String {
    source
        .source_path
        .as_path()
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(source.source_path.as_str())
        .to_string()
}

fn refresh_preview_summary(preview: &TileSetRefreshPreview) -> String {
    let affected_placements = preview.affected_placement_counts.values().sum::<usize>();
    format!(
        "Added {} · Changed {} · Removed {} · Unresolved {} · Placements {}",
        preview.reconciliation.added.len(),
        preview.reconciliation.changed.len(),
        preview.reconciliation.removed.len(),
        preview.reconciliation.unresolved_ids().len(),
        affected_placements,
    )
}

fn source_error_summary(error: &str) -> String {
    format!("Source error: {error}")
}

struct PendingRefresh {
    set_id: TileSetId,
    sheet: GridSheetExport,
    preview: TileSetRefreshPreview,
    choices: BTreeMap<TileDefId, TileSetRefreshChoice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefreshChoiceOption {
    Remove,
    AssignTo(GridCell),
}

impl Display for RefreshChoiceOption {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::Remove => formatter.write_str("Remove tile"),
            Self::AssignTo(cell) => write!(formatter, "Use cell {}, {}", cell.column, cell.row),
        }
    }
}

/// Source-link controls for importing and refreshing Aseprite tile sets.
pub struct TilemapSourceModule {
    pending_refresh: Option<PendingRefresh>,
    status_message: Option<String>,
    body_height: f32,
    import_grid: TileGrid,
    last_selected_set_id: Option<TileSetId>,
    import_grid_initialized: bool,
}

impl TilemapSourceModule {
    pub fn new() -> Self {
        Self {
            pending_refresh: None,
            status_message: None,
            body_height: GRID_ROW_HEIGHT * 2.0 + ROW_GAP + BUTTON_HEIGHT,
            import_grid: default_grid(),
            last_selected_set_id: None,
            import_grid_initialized: false,
        }
    }

    fn begin_refresh(
        &mut self,
        set_id: TileSetId,
        set: TileSet,
        game_ctx: &mut GameCtxMut,
    ) {
        let Some(source) = set.source.clone() else {
            self.set_error("Tile set has no Aseprite source link".to_string());
            return;
        };
        let resources_root = resources_folder_current();
        let source_path = resources_root.join(source.source_path.as_path());
        let sheet = match prepare_grid_sheet(&source_path, set.grid) {
            Ok(sheet) => sheet,
            Err(error) => {
                self.set_error(error);
                return;
            }
        };
        let sprite_key = AssetKey::Sprite(set.sprite_id);
        let Some(sprite_record) = game_ctx.asset_registry.record(sprite_key) else {
            self.set_error("Tile-set sprite is not registered".to_string());
            return;
        };
        let sprite_resource_path = match ResourceKey::from_native(&sprite_record.path) {
            Ok(path) => path,
            Err(error) => {
                self.set_error(format!("Tile-set sprite path is invalid: {error}"));
                return;
            }
        };
        let sprite_path = resources_root.join(sprite_resource_path.as_path());
        let old_png = match fs::read(&sprite_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.set_error(format!("Failed to read tile-set sprite: {error}"));
                return;
            }
        };
        let old_regions = match regions_for_set(&set) {
            Ok(regions) => regions,
            Err(error) => {
                self.set_error(error);
                return;
            }
        };
        let placement_counts = set
            .tile_ids
            .iter()
            .map(|tile_id| {
                (
                    *tile_id,
                    game_ctx.ecs.tile_entities_for_definition(*tile_id).len(),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let preview = match preview_source_refresh(
            &source,
            &old_png,
            &old_regions,
            &sheet,
            &placement_counts,
        ) {
            Ok(preview) => preview,
            Err(error) => {
                self.set_error(error);
                return;
            }
        };
        let summary = refresh_preview_summary(&preview);
        if preview.reconciliation.changed.is_empty()
            && preview.reconciliation.added.is_empty()
            && preview.reconciliation.removed.is_empty()
            && preview.reconciliation.ambiguous.is_empty()
        {
            self.status_message = Some(format!("{summary} — no refresh needed"));
            return;
        }
        self.pending_refresh = Some(PendingRefresh {
            set_id,
            sheet,
            preview,
            choices: BTreeMap::new(),
        });
        self.status_message = Some(format!("Refresh preview: {summary}"));
    }

    fn set_error(&mut self, error: String) {
        let summary = source_error_summary(&error);
        self.status_message = Some(summary.clone());
        push_toast(summary, 3.0);
    }

    fn draw_pending_refresh(&mut self, ctx: &mut WgpuContext, rect: Rect) -> f32 {
        let Some(mut pending) = self.pending_refresh.take() else {
            return 0.0;
        };
        let summary = refresh_preview_summary(&pending.preview);
        ctx.draw_text(
            &summary,
            rect.x,
            rect.y + layout::FIELD_TEXT_SIZE_16,
            layout::FIELD_TEXT_SIZE_16,
            colors::DEFAULT_TEXT_COLOR,
        );
        let mut y = rect.y + BUTTON_HEIGHT + ROW_GAP;
        let unresolved = pending.preview.reconciliation.unresolved_ids();
        for tile_id in unresolved {
            let candidates = pending
                .preview
                .reconciliation
                .ambiguous
                .get(&tile_id)
                .cloned()
                .unwrap_or_else(|| pending.preview.reconciliation.added.clone());
            let used_by_other_choices = pending
                .choices
                .iter()
                .filter_map(|(other_id, choice)| match choice {
                    TileSetRefreshChoice::AssignTo(cell) if *other_id != tile_id => Some(*cell),
                    _ => None,
                })
                .collect::<BTreeSet<_>>();
            let mut options = vec![RefreshChoiceOption::Remove];
            options.extend(
                candidates
                    .into_iter()
                    .filter(|cell| !used_by_other_choices.contains(cell))
                    .map(RefreshChoiceOption::AssignTo),
            );
            let selected_label = pending
                .choices
                .get(&tile_id)
                .map(choice_label)
                .unwrap_or_else(|| "Choose resolution".to_string());
            let row_rect = Rect::new(rect.x, y, rect.w, BUTTON_HEIGHT);
            ctx.draw_text(
                &format!("Tile {}", tile_id.0),
                row_rect.x,
                row_rect.y + layout::FIELD_TEXT_SIZE_16,
                layout::FIELD_TEXT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            let dropdown_rect = Rect::new(
                row_rect.x + 70.0,
                row_rect.y,
                (row_rect.w - 70.0).max(0.0),
                BUTTON_HEIGHT,
            );
            let widget_id = WidgetId(REFRESH_CHOICE_WIDGET_BASE.wrapping_add(tile_id.0));
            if let Some(choice) = Dropdown::new(
                widget_id,
                dropdown_rect,
                &selected_label,
                &options,
                |option| option.to_string(),
            )
            .menu_style()
            .show(ctx)
            {
                let choice = match choice {
                    RefreshChoiceOption::Remove => TileSetRefreshChoice::Remove,
                    RefreshChoiceOption::AssignTo(cell) => TileSetRefreshChoice::AssignTo(cell),
                };
                pending.choices.insert(tile_id, choice);
            }
            y += BUTTON_HEIGHT + ROW_GAP;
        }

        let apply_rect = Rect::new(rect.x, y, ACTION_BUTTON_WIDTH, BUTTON_HEIGHT);
        let cancel_rect = Rect::new(
            apply_rect.x + ACTION_BUTTON_WIDTH + ROW_GAP,
            y,
            ACTION_BUTTON_WIDTH,
            BUTTON_HEIGHT,
        );
        let complete = pending.choices.len() == pending.preview.reconciliation.unresolved_ids().len();
        let apply = Button::new(apply_rect, "Apply Refresh")
            .blocked(!complete)
            .interaction_id(APPLY_REFRESH_WIDGET)
            .show(ctx);
        let cancel = Button::new(cancel_rect, "Cancel")
            .interaction_id(CANCEL_REFRESH_WIDGET)
            .show(ctx);
        let height = y + BUTTON_HEIGHT - rect.y;

        if cancel {
            self.status_message = Some("Refresh cancelled".to_string());
        } else if apply {
            match RefreshAsepriteTilesetCmd::new(
                pending.set_id,
                pending.sheet.clone(),
                pending.preview.clone(),
                pending.choices.clone(),
            ) {
                Ok(command) => {
                    push_command(Box::new(command));
                    self.status_message = Some("Refresh queued".to_string());
                }
                Err(error) => {
                    self.set_error(error);
                    self.pending_refresh = Some(pending);
                }
            }
        } else {
            self.pending_refresh = Some(pending);
        }
        height
    }
}

impl PropertyModule<super::TilemapPaneState> for TilemapSourceModule {
    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        state: &mut super::TilemapPaneState,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) {
        let selected_set = state
            .selected_set_id
            .and_then(|set_id| game_ctx.tile_registry.get_set(set_id).cloned());
        let source_linked = selected_set.as_ref().is_some_and(|set| set.source.is_some());
        if self
            .pending_refresh
            .as_ref()
            .is_some_and(|pending| Some(pending.set_id) != state.selected_set_id)
        {
            self.pending_refresh = None;
            self.status_message = Some("Refresh cancelled because the selected set changed".to_string());
        }

        if !self.import_grid_initialized || self.last_selected_set_id != state.selected_set_id {
            self.import_grid = selected_set
                .as_ref()
                .map(|set| set.grid)
                .unwrap_or_else(default_grid);
            self.last_selected_set_id = state.selected_set_id;
            self.import_grid_initialized = true;
        }
        draw_grid_fields(ctx, rect, &mut self.import_grid);
        let import_rect = Rect::new(
            rect.x,
            rect.y + GRID_ROW_HEIGHT * 2.0 + ROW_GAP,
            IMPORT_BUTTON_WIDTH,
            BUTTON_HEIGHT,
        );
        let controls = source_control_availability(source_linked);
        if controls.import && Button::new(import_rect, "Import").show(ctx) {
            let path = rfd::FileDialog::new()
                .add_filter("Aseprite files", &["ase", "aseprite"])
                .pick_file();
            if let Some(path) = path {
                match ImportAsepriteTilesetCmd::new(path, self.import_grid) {
                    Ok(command) => {
                        push_command(Box::new(command));
                        state.pending_select_newest_set = true;
                        self.status_message = Some("Aseprite tile set queued for import".to_string());
                    }
                    Err(error) => self.set_error(error),
                }
            }
        }

        let mut y = import_rect.bottom();
        if let Some(set) = selected_set {
            if let Some(source) = &set.source {
                let label_rect = Rect::new(
                    rect.x,
                    import_rect.bottom() + ROW_GAP,
                    rect.w,
                    BUTTON_HEIGHT,
                );
                ctx.draw_text(
                    &source_path_label(source),
                    label_rect.x,
                    label_rect.y + layout::FIELD_TEXT_SIZE_16,
                    layout::FIELD_TEXT_SIZE_16,
                    colors::DEFAULT_TEXT_COLOR,
                );
                let action_gap = ROW_GAP;
                let action_width = ((rect.w - action_gap) / 2.0).max(0.0);
                let actions_y = label_rect.bottom() + ROW_GAP;
                let open_rect = Rect::new(rect.x, actions_y, action_width, BUTTON_HEIGHT);
                let refresh_rect = Rect::new(
                    open_rect.right() + action_gap,
                    actions_y,
                    action_width,
                    BUTTON_HEIGHT,
                );
                if controls.open_source && Button::new(open_rect, "Open Source").show(ctx) {
                    let source_path = resources_folder_current().join(source.source_path.as_path());
                    if source_path.is_file() {
                        if let Err(error) = open_file_with_default(&source_path) {
                            self.set_error(error);
                        }
                    } else {
                        self.set_error(format!("Aseprite source does not exist: {}", source_path.display()));
                    }
                }
                if controls.refresh_tiles && Button::new(refresh_rect, "Refresh Tiles").show(ctx) {
                    self.begin_refresh(set.id, set.clone(), game_ctx);
                }
                y = open_rect.bottom();
            }
        }
        if let Some(status) = &self.status_message {
            y += ROW_GAP;
            ctx.draw_text(
                status,
                rect.x,
                y + layout::FIELD_TEXT_SIZE_16,
                layout::FIELD_TEXT_SIZE_16,
                if status.starts_with("Source error:") { Color::RED } else { colors::DEFAULT_TEXT_COLOR },
            );
            y += BUTTON_HEIGHT;
        }

        if self.pending_refresh.is_some() {
            y += ROW_GAP;
            y += self.draw_pending_refresh(
                ctx,
                Rect::new(rect.x, y, rect.w, 0.0),
            );
        }
        self.body_height = y - rect.y;
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .padding(4.0, 4.0)
            .block(self.body_height)
    }

    fn title(&self) -> &str {
        "Aseprite Import"
    }
}

fn default_grid() -> TileGrid {
    TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 0,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    }
}

fn draw_grid_fields(ctx: &mut WgpuContext, rect: Rect, grid: &mut TileGrid) {
    let gap = ROW_GAP;
    let field_width = ((rect.w - gap * 2.0) / 3.0).max(0.0);
    let first_y = rect.y;
    let second_y = rect.y + GRID_ROW_HEIGHT;
    let max = i32::MAX as u32;
    grid.tile_width = draw_grid_input(
        ctx,
        "Tile width",
        Rect::new(rect.x, first_y, field_width, GRID_ROW_HEIGHT),
        GRID_FIELD_IDS[0],
        grid.tile_width,
        1,
        max,
    );
    grid.tile_height = draw_grid_input(
        ctx,
        "Tile height",
        Rect::new(rect.x + field_width + gap, first_y, field_width, GRID_ROW_HEIGHT),
        GRID_FIELD_IDS[1],
        grid.tile_height,
        1,
        max,
    );
    grid.margin_x = draw_grid_input(
        ctx,
        "Margin X",
        Rect::new(rect.x + (field_width + gap) * 2.0, first_y, field_width, GRID_ROW_HEIGHT),
        GRID_FIELD_IDS[2],
        grid.margin_x,
        0,
        max,
    );
    grid.margin_y = draw_grid_input(
        ctx,
        "Margin Y",
        Rect::new(rect.x, second_y, field_width, GRID_ROW_HEIGHT),
        GRID_FIELD_IDS[3],
        grid.margin_y,
        0,
        max,
    );
    grid.spacing_x = draw_grid_input(
        ctx,
        "Spacing X",
        Rect::new(rect.x + field_width + gap, second_y, field_width, GRID_ROW_HEIGHT),
        GRID_FIELD_IDS[4],
        grid.spacing_x,
        0,
        max,
    );
    grid.spacing_y = draw_grid_input(
        ctx,
        "Spacing Y",
        Rect::new(rect.x + (field_width + gap) * 2.0, second_y, field_width, GRID_ROW_HEIGHT),
        GRID_FIELD_IDS[5],
        grid.spacing_y,
        0,
        max,
    );
}

fn draw_grid_input(
    ctx: &mut WgpuContext,
    label: &str,
    rect: Rect,
    id: WidgetId,
    current: u32,
    min: u32,
    max: u32,
) -> u32 {
    ctx.draw_text(
        label,
        rect.x,
        rect.y + 12.0,
        layout::FIELD_TEXT_SIZE_16,
        colors::DEFAULT_TEXT_COLOR,
    );
    let min = min.min(i32::MAX as u32) as i32;
    let max = max.max(min as u32).min(i32::MAX as u32) as i32;
    let current = current.clamp(min as u32, max as u32) as i32;
    let (value, _) = widgets::NumberInput::new(
        id,
        Rect::new(rect.x, rect.y + 17.0, rect.w, 25.0),
        current,
    )
    .min(min)
    .max(max)
    .show(ctx);
    value.clamp(min, max) as u32
}

fn regions_for_set(set: &TileSet) -> Result<Vec<(TileDefId, TileRegion)>, String> {
    set.tile_ids
        .iter()
        .map(|tile_id| {
            set.region_for(*tile_id)
                .map(|region| (*tile_id, region))
                .ok_or_else(|| "Tile set is missing an entry region".to_string())
        })
        .collect()
}

fn choice_label(choice: &TileSetRefreshChoice) -> String {
    match choice {
        TileSetRefreshChoice::Remove => "Remove tile".to_string(),
        TileSetRefreshChoice::AssignTo(cell) => {
            format!("Use cell {}, {}", cell.column, cell.row)
        }
    }
}
