use super::{TilemapPaneState, sorted_tile_set_ids};
use crate::commands::tilemap::{CreateTileSetCmd, DeleteTileSetCmd};
use crate::editor_global::push_command;
use crate::shared::scene_ui::inspector::InspectorContext;
use bishop::prelude::*;
use engine_core::ecs::{CurrentRoom, SpriteId};
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::game::GameCtxMut;
use engine_core::storage::assets_folder;
use engine_core::theme::with_theme;
use engine_core::tiles::{TileGrid, TileSetId};
use engine_core::worlds::RoomId;
use std::collections::{BTreeSet, HashSet};
use widgets::constants::{colors, layout};
use widgets::*;

const ACTIONS_HEIGHT: f32 = layout::DEFAULT_FIELD_HEIGHT;
const ACTIONS_GAP: f32 = layout::WIDGET_SPACING;
const SEARCH_HEIGHT: f32 = 26.0;
const SEARCH_GAP: f32 = 6.0;
const SET_HEADER_HEIGHT: f32 = 30.0;
const ENTRY_HEIGHT: f32 = 40.0;
const ROW_GAP: f32 = 6.0;
const PREVIEW_SIZE: f32 = 28.0;
const BRUSH_BUTTON_WIDTH: f32 = 72.0;
const CONFIRM_HEIGHT: f32 = layout::DEFAULT_FIELD_HEIGHT * 2.0 + layout::WIDGET_SPACING;
const SET_NAME_ID: WidgetId = WidgetId(0x5449_4c45);
const GRID_INPUT_IDS: [WidgetId; 6] = [
    WidgetId(0x5449_4c01),
    WidgetId(0x5449_4c02),
    WidgetId(0x5449_4c03),
    WidgetId(0x5449_4c04),
    WidgetId(0x5449_4c05),
    WidgetId(0x5449_4c06),
];
const SET_FORM_HEIGHT: f32 = 210.0;

/// Tile-set library for browsing sets and choosing a brush entry.
pub struct TilemapLibraryModule {
    search_id: WidgetId,
    search_query: String,
    expanded_sets: HashSet<TileSetId>,
    last_selected_set_id: Option<TileSetId>,
    source_sprite: Option<(SpriteId, u32, u32)>,
    set_name: String,
    grid: TileGrid,
    creation_form_height: f32,
    visible_content_height: f32,
    confirmation_height: f32,
}

impl TilemapLibraryModule {
    pub fn new() -> Self {
        Self {
            search_id: WidgetId::default(),
            search_query: String::new(),
            expanded_sets: HashSet::new(),
            last_selected_set_id: None,
            source_sprite: None,
            set_name: String::new(),
            grid: TileGrid {
                tile_width: 8,
                tile_height: 8,
                margin_x: 0,
                margin_y: 0,
                spacing_x: 0,
                spacing_y: 0,
            },
            creation_form_height: 0.0,
            visible_content_height: SET_HEADER_HEIGHT,
            confirmation_height: 0.0,
        }
    }
}

impl super::super::PropertyModule<TilemapPaneState> for TilemapLibraryModule {
    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        state: &mut TilemapPaneState,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) {
        let registry = &*game_ctx.tile_registry;
        let set_ids = sorted_tile_set_ids(registry);
        self.expanded_sets.retain(|set_id| registry.get_set(*set_id).is_some());
        if self.last_selected_set_id != state.selected_set_id {
            if let Some(set_id) = state.selected_set_id {
                self.expanded_sets.insert(set_id);
            }
            self.last_selected_set_id = state.selected_set_id;
        }

        let create_rect = Rect::new(rect.x, rect.y, 110.0, ACTIONS_HEIGHT);
        if Button::new(create_rect, "Choose PNG").show(ctx) {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG images", &["png"])
                .set_directory(assets_folder())
                .pick_file()
            {
                let normalized_path = game_ctx.sprite_manager.normalize_path(path.clone());
                let sprite_id = {
                    let asset_registry = &mut *game_ctx.asset_registry;
                    let sprite_manager = &mut *game_ctx.sprite_manager;
                    sprite_manager.get_or_load(asset_registry, ctx, &normalized_path)
                };
                if let Some(sprite_id) = sprite_id {
                    let texture = game_ctx.sprite_manager.get_texture_from_id(ctx, sprite_id);
                    let source_width = texture.width().max(1.0) as u32;
                    let source_height = texture.height().max(1.0) as u32;
                    self.source_sprite = Some((sprite_id, source_width, source_height));
                    self.set_name = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("Tile Set")
                        .to_string();
                    self.grid.tile_width = source_width;
                    self.grid.tile_height = source_height;
                    self.grid.margin_x = 0;
                    self.grid.margin_y = 0;
                    self.grid.spacing_x = 0;
                    self.grid.spacing_y = 0;
                }
            }
        }

        let delete_rect = Rect::new(
            create_rect.x + create_rect.w + layout::WIDGET_SPACING,
            create_rect.y,
            110.0,
            ACTIONS_HEIGHT,
        );
        if Button::new(delete_rect, "Delete Set")
            .blocked(state.selected_set_id.is_none())
            .show(ctx)
        {
            state.pending_delete_set = state.selected_set_id;
        }

        let search_rect = Rect::new(
            rect.x,
            rect.y + ACTIONS_HEIGHT + ACTIONS_GAP,
            rect.w,
            SEARCH_HEIGHT,
        );
        let (search_query, _) = TextInput::new(self.search_id, search_rect, &self.search_query)
            .clear_button()
            .show(ctx);
        self.search_query = search_query;
        let query = self.search_query.trim().to_lowercase();

        let mut y = search_rect.bottom() + SEARCH_GAP;
        self.creation_form_height = 0.0;
        if let Some((sprite_id, source_width, source_height)) = self.source_sprite {
            ctx.draw_text(
                &format!("Sprite {} · {}×{}", sprite_id.0, source_width, source_height),
                rect.x,
                y + 15.0,
                layout::FIELD_TEXT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            ctx.draw_text(
                "Set name",
                rect.x,
                y + 35.0,
                layout::FIELD_TEXT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            let name_rect = Rect::new(rect.x + 66.0, y + 20.0, rect.w - 66.0, 26.0);
            let (set_name, _) = TextInput::new(SET_NAME_ID, name_rect, &self.set_name).show(ctx);
            self.set_name = set_name;

            let field_gap = layout::WIDGET_SPACING;
            let field_width = ((rect.w - field_gap * 2.0) / 3.0).max(0.0);
            let first_row_y = y + 48.0;
            let second_row_y = first_row_y + 47.0;
            let source_width_max = source_width.min(i32::MAX as u32);
            let source_height_max = source_height.min(i32::MAX as u32);
            self.grid.tile_width = draw_grid_input(
                ctx,
                "Tile width",
                Rect::new(rect.x, first_row_y, field_width, 44.0),
                GRID_INPUT_IDS[0],
                self.grid.tile_width,
                1,
                source_width_max,
            );
            self.grid.tile_height = draw_grid_input(
                ctx,
                "Tile height",
                Rect::new(rect.x + field_width + field_gap, first_row_y, field_width, 44.0),
                GRID_INPUT_IDS[1],
                self.grid.tile_height,
                1,
                source_height_max,
            );
            self.grid.margin_x = draw_grid_input(
                ctx,
                "Margin X",
                Rect::new(rect.x + (field_width + field_gap) * 2.0, first_row_y, field_width, 44.0),
                GRID_INPUT_IDS[2],
                self.grid.margin_x,
                0,
                source_width_max,
            );
            self.grid.margin_y = draw_grid_input(
                ctx,
                "Margin Y",
                Rect::new(rect.x, second_row_y, field_width, 44.0),
                GRID_INPUT_IDS[3],
                self.grid.margin_y,
                0,
                source_height_max,
            );
            self.grid.spacing_x = draw_grid_input(
                ctx,
                "Spacing X",
                Rect::new(rect.x + field_width + field_gap, second_row_y, field_width, 44.0),
                GRID_INPUT_IDS[4],
                self.grid.spacing_x,
                0,
                source_width_max,
            );
            self.grid.spacing_y = draw_grid_input(
                ctx,
                "Spacing Y",
                Rect::new(rect.x + (field_width + field_gap) * 2.0, second_row_y, field_width, 44.0),
                GRID_INPUT_IDS[5],
                self.grid.spacing_y,
                0,
                source_height_max,
            );

            let grid_error = self.grid.regions_for_source(source_width, source_height).err();
            let name_is_empty = self.set_name.trim().is_empty();
            let error_text = if name_is_empty {
                Some("Set name cannot be empty".to_string())
            } else {
                grid_error.map(|error| error.to_string())
            };
            if let Some(error) = &error_text {
                ctx.draw_text(
                    error,
                    rect.x,
                    y + 148.0,
                    layout::FIELD_TEXT_SIZE_16,
                    Color::RED,
                );
            }
            let create_set_rect = Rect::new(rect.x, y + 164.0, 105.0, layout::DEFAULT_FIELD_HEIGHT);
            if Button::new(create_set_rect, "Create Set")
                .blocked(error_text.is_some())
                .show(ctx)
            {
                push_command(Box::new(CreateTileSetCmd::new(
                    self.set_name.clone(),
                    sprite_id,
                    self.grid,
                    source_width,
                    source_height,
                )));
                state.pending_select_newest_set = true;
                self.source_sprite = None;
            }
            let cancel_rect = Rect::new(
                create_set_rect.x + create_set_rect.w + layout::WIDGET_SPACING,
                create_set_rect.y,
                75.0,
                layout::DEFAULT_FIELD_HEIGHT,
            );
            if Button::new(cancel_rect, "Cancel").show(ctx) {
                self.source_sprite = None;
            }
            self.creation_form_height = SET_FORM_HEIGHT;
            y += SET_FORM_HEIGHT + ACTIONS_GAP;
        }

        self.confirmation_height = 0.0;
        if let Some(set_id) = state.pending_delete_set {
            if let Some(set) = registry.get_set(set_id) {
                let mut placements = HashSet::new();
                let mut rooms = BTreeSet::<RoomId>::new();
                for tile_id in &set.tile_ids {
                    for &entity in game_ctx.ecs.tile_entities_for_definition(*tile_id) {
                        if placements.insert(entity) {
                            if let Some(current_room) = game_ctx.ecs.get::<CurrentRoom>(entity) {
                                rooms.insert(current_room.room_id);
                            }
                        }
                    }
                }
                let room_summary = if rooms.is_empty() {
                    "none".to_string()
                } else {
                    rooms.iter().map(|room_id| room_id.0.to_string()).collect::<Vec<_>>().join(", ")
                };
                ctx.draw_text(
                    &format!("Delete '{}' and {} placements?", set.name, placements.len()),
                    rect.x,
                    y + 16.0,
                    layout::DEFAULT_FONT_SIZE_16,
                    colors::DEFAULT_TEXT_COLOR,
                );
                ctx.draw_text(
                    &format!("Affected rooms: {room_summary}"),
                    rect.x,
                    y + 34.0,
                    layout::FIELD_TEXT_SIZE_16,
                    colors::DEFAULT_TEXT_COLOR,
                );
                let confirm_rect = Rect::new(rect.x, y + 42.0, 180.0, layout::DEFAULT_FIELD_HEIGHT);
                if Button::new(confirm_rect, "Delete Set + Placements").show(ctx) {
                    let tile_ids = set.tile_ids.clone();
                    push_command(Box::new(DeleteTileSetCmd::new(set_id)));
                    if state.selected_tile_id.is_some_and(|tile_id| tile_ids.contains(&tile_id)) {
                        state.selected_tile_id = None;
                    }
                    if state.brush_tile_id.is_some_and(|tile_id| tile_ids.contains(&tile_id)) {
                        state.brush_tile_id = None;
                    }
                    state.pending_delete_set = None;
                }
                let cancel_rect = Rect::new(
                    confirm_rect.x + confirm_rect.w + layout::WIDGET_SPACING,
                    confirm_rect.y,
                    75.0,
                    layout::DEFAULT_FIELD_HEIGHT,
                );
                if Button::new(cancel_rect, "Cancel").show(ctx) {
                    state.pending_delete_set = None;
                }
                self.confirmation_height = CONFIRM_HEIGHT;
                y += CONFIRM_HEIGHT + ACTIONS_GAP;
            } else {
                state.pending_delete_set = None;
            }
        }

        self.visible_content_height = 0.0;
        let mut any_entries = false;
        for set_id in set_ids {
            let Some(set) = registry.get_set(set_id) else {
                continue;
            };
            let set_matches = matches_query(&set.name, &query);
            let visible_entries: Vec<_> = set
                .tile_ids
                .iter()
                .copied()
                .filter(|tile_id| {
                    set_matches || matches_query(&format!("Tile {}", tile_id.0), &query)
                })
                .collect();
            if !set_matches && visible_entries.is_empty() {
                continue;
            }
            any_entries = true;
            self.visible_content_height += SET_HEADER_HEIGHT + ROW_GAP;

            let header_rect = Rect::new(rect.x, y, rect.w, SET_HEADER_HEIGHT);
            let expanded = self.expanded_sets.contains(&set_id);
            let header_label = format!(
                "{} {} ({})",
                if expanded { "▾" } else { "▸" },
                set.name,
                set.tile_ids.len()
            );
            if Button::new(header_rect, &header_label)
                .active(state.selected_set_id == Some(set_id))
                .show(ctx)
            {
                state.select_set(registry, set_id);
                if !self.expanded_sets.remove(&set_id) {
                    self.expanded_sets.insert(set_id);
                }
            }
            y += SET_HEADER_HEIGHT + ROW_GAP;

            if !expanded {
                continue;
            }
            for tile_id in visible_entries {
                let Some(source) = set.region_for(tile_id).map(|region| region.to_source_rect()) else {
                    continue;
                };
                self.visible_content_height += ENTRY_HEIGHT + ROW_GAP;
                let row_rect = Rect::new(rect.x + 12.0, y, rect.w - 12.0, ENTRY_HEIGHT);
                let brush_rect = Rect::new(
                    row_rect.x + row_rect.w - BRUSH_BUTTON_WIDTH,
                    row_rect.y + 5.0,
                    BRUSH_BUTTON_WIDTH,
                    layout::DEFAULT_FIELD_HEIGHT,
                );
                let select_rect = Rect::new(
                    row_rect.x,
                    row_rect.y,
                    row_rect.w - BRUSH_BUTTON_WIDTH - layout::WIDGET_SPACING,
                    row_rect.h,
                );
                let selected = state.selected_tile_id == Some(tile_id);
                let brush_selected = state.brush_tile_id == Some(tile_id);
                let row_bg = if selected {
                    with_theme(|theme| theme.panel)
                } else {
                    Color::new(0.0, 0.0, 0.0, 0.25)
                };
                let row_border = if brush_selected { Color::RED } else { Color::WHITE };
                ctx.draw_rectangle(row_rect.x, row_rect.y, row_rect.w, row_rect.h, row_bg);
                ctx.draw_rectangle_lines(row_rect.x, row_rect.y, row_rect.w, row_rect.h, 2.0, row_border);

                if Button::new(select_rect, "").plain().show(ctx) {
                    state.select_entry(registry, tile_id);
                }
                if Button::new(brush_rect, if brush_selected { "Using" } else { "Brush" }).show(ctx) {
                    state.set_brush_entry(registry, tile_id);
                }

                let preview_rect = Rect::new(row_rect.x + 6.0, row_rect.y + 6.0, PREVIEW_SIZE, PREVIEW_SIZE);
                let texture = game_ctx.sprite_manager.get_texture_from_id(ctx, set.sprite_id);
                ctx.draw_texture_ex(
                    texture,
                    preview_rect.x,
                    preview_rect.y,
                    Color::WHITE,
                    DrawTextureParams {
                        source: Some(source),
                        dest_size: Some(vec2(preview_rect.w, preview_rect.h)),
                        ..Default::default()
                    },
                );
                ctx.draw_text(
                    &format!("Tile {}", tile_id.0),
                    preview_rect.x + PREVIEW_SIZE + 8.0,
                    row_rect.y + 17.0,
                    layout::DEFAULT_FONT_SIZE_16,
                    colors::DEFAULT_TEXT_COLOR,
                );
                y += ENTRY_HEIGHT + ROW_GAP;
            }
        }

        if !any_entries {
            let empty_message = if query.is_empty() { "No tile sets yet" } else { "No matching tile sets" };
            ctx.draw_text(
                empty_message,
                rect.x,
                y + 20.0,
                layout::DEFAULT_FONT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            self.visible_content_height = SET_HEADER_HEIGHT;
        }
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .block(ACTIONS_HEIGHT)
            .gap(ACTIONS_GAP)
            .block(SEARCH_HEIGHT)
            .gap(SEARCH_GAP)
            .block(self.creation_form_height)
            .gap(if self.creation_form_height > 0.0 { ACTIONS_GAP } else { 0.0 })
            .block(self.confirmation_height)
            .gap(if self.confirmation_height > 0.0 { ACTIONS_GAP } else { 0.0 })
            .block(self.visible_content_height)
    }

    fn title(&self) -> &str {
        "Library"
    }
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
    let input_rect = Rect::new(rect.x, rect.y + 17.0, rect.w, 25.0);
    let (value, _) = NumberInput::new(id, input_rect, current)
        .min(min)
        .max(max)
        .show(ctx);
    value.clamp(min, max) as u32
}
