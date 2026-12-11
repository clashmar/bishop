use super::palette_grid::draw_palette_grid;
use super::{TilemapPaneState, sorted_tile_set_ids};
use crate::commands::tilemap::CreateTileSetCmd;
use crate::editor_global::{push_command, push_editor_action};
use crate::gui::modals::delete_tile_set::DeleteTileSetModal;
use crate::shared::scene_ui::inspector::InspectorContext;
use bishop::prelude::*;
use engine_core::ecs::{CurrentRoom, SpriteId};
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::game::GameCtxMut;
use engine_core::storage::assets_folder;
use engine_core::tiles::{TileGrid, TileSetId};
use engine_core::worlds::RoomId;
use std::collections::{BTreeSet, HashSet};
use std::fmt::{Display, Formatter, Result as FmtResult};
use widgets::constants::{colors, layout};
use widgets::*;

const ACTIONS_HEIGHT: f32 = layout::DEFAULT_FIELD_HEIGHT;
const ACTIONS_TOP_PADDING: f32 = 6.0;
const FORM_GAP: f32 = layout::WIDGET_SPACING;
const SET_SELECTOR_HEIGHT: f32 = 30.0;
const SET_SELECTOR_GAP: f32 = 12.0;
const SET_NAME_ID: WidgetId = WidgetId(0x5449_4c45);
const SET_SELECTOR_ID: WidgetId = WidgetId(0x5449_4c50);
const GRID_INPUT_IDS: [WidgetId; 6] = [
    WidgetId(0x5449_4c01),
    WidgetId(0x5449_4c02),
    WidgetId(0x5449_4c03),
    WidgetId(0x5449_4c04),
    WidgetId(0x5449_4c05),
    WidgetId(0x5449_4c06),
];
const SET_FORM_HEIGHT: f32 = 210.0;

#[derive(Clone, Debug, PartialEq, Eq)]
struct TileSetChoice {
    id: TileSetId,
    name: String,
}

impl Display for TileSetChoice {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.name)
    }
}

/// Tile-set library for browsing sets and choosing a brush entry.
pub struct TilemapLibraryModule {
    set_selector_id: WidgetId,
    source_sprite: Option<(SpriteId, u32, u32)>,
    set_name: String,
    grid: TileGrid,
    creation_form_height: f32,
    visible_content_height: f32,
}

impl TilemapLibraryModule {
    pub fn new() -> Self {
        Self {
            set_selector_id: SET_SELECTOR_ID,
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
            visible_content_height: 0.0,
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
        let (create_rect, delete_rect) = action_button_rects(rect);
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

        if Button::new(delete_rect, "Delete Set")
            .blocked(state.selected_set_id.is_none())
            .show(ctx)
        {
            if let Some(set_id) = state.selected_set_id {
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
                    let message = delete_confirmation_message(&set.name, placements.len(), rooms.len());
                    let modal = DeleteTileSetModal::create(ctx, set_id, message);
                    push_editor_action(move |editor| editor.modal = modal);
                }
            }
        }

        let selector_rect = Rect::new(
            rect.x,
            rect.y + ACTIONS_TOP_PADDING + ACTIONS_HEIGHT + SET_SELECTOR_GAP,
            rect.w,
            SET_SELECTOR_HEIGHT,
        );
        let choices = sorted_tile_set_ids(registry)
            .into_iter()
            .filter_map(|set_id| {
                registry.get_set(set_id).map(|set| TileSetChoice {
                    id: set_id,
                    name: set.name.clone(),
                })
            })
            .collect::<Vec<_>>();
        let selected_label = state
            .selected_set_id
            .and_then(|set_id| registry.get_set(set_id))
            .map(|set| set.name.clone())
            .unwrap_or_else(|| "Select tile set".to_string());
        let selected_choice = if choices.is_empty() {
            Button::new(selector_rect, &selected_label).blocked(true).show(ctx);
            None
        } else {
            Dropdown::new(
                self.set_selector_id,
                selector_rect,
                &selected_label,
                &choices,
                |choice| choice.to_string(),
            )
            .filterable()
            .show(ctx)
        };
        if let Some(choice) = selected_choice {
            if state.selected_set_id != Some(choice.id) {
                state.select_set(registry, choice.id);
            }
        }

        let mut y = selector_rect.bottom() + SET_SELECTOR_GAP;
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
            y += SET_FORM_HEIGHT + FORM_GAP;
        }

        self.visible_content_height = 0.0;
        if let Some(set_id) = state.selected_set_id {
            if let Some(set) = registry.get_set(set_id) {
                self.visible_content_height = draw_palette_grid(
                    ctx,
                    Rect::new(rect.x, y, rect.w, 0.0),
                    set,
                    state,
                    registry,
                    &mut *game_ctx.sprite_manager,
                );
            }
        } else {
            ctx.draw_text(
                "No tile sets yet",
                rect.x,
                y + layout::DEFAULT_FONT_SIZE_16,
                layout::DEFAULT_FONT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            self.visible_content_height = layout::DEFAULT_FONT_SIZE_16 + 4.0;
        }
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        InspectorBodyLayout::new()
            .padding(4.0, 4.0)
            .block(ACTIONS_TOP_PADDING + ACTIONS_HEIGHT)
            .gap(SET_SELECTOR_GAP)
            .block(SET_SELECTOR_HEIGHT)
            .gap(SET_SELECTOR_GAP)
            .block(self.creation_form_height)
            .gap(if self.creation_form_height > 0.0 { FORM_GAP } else { 0.0 })
            .block(self.visible_content_height)
    }

    fn title(&self) -> &str {
        "Library"
    }
}

fn action_button_rects(row_rect: Rect) -> (Rect, Rect) {
    let gap = layout::WIDGET_SPACING;
    let width = ((row_rect.w - gap) / 2.0).max(0.0);
    let y = row_rect.y + ACTIONS_TOP_PADDING;
    let choose_png = Rect::new(row_rect.x, y, width, ACTIONS_HEIGHT);
    let delete_set = Rect::new(choose_png.right() + gap, y, width, ACTIONS_HEIGHT);
    (choose_png, delete_set)
}

fn delete_confirmation_message(set_name: &str, placement_count: usize, room_count: usize) -> String {
    if placement_count == 0 {
        return format!("Delete {set_name}?");
    }
    let placement_label = if placement_count == 1 { "placement" } else { "placements" };
    let room_label = if room_count == 1 { "room" } else { "rooms" };
    format!("Delete {set_name}? {placement_count} {placement_label} · {room_count} {room_label}")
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

#[cfg(test)]
mod tests {
    use super::{action_button_rects, delete_confirmation_message};
    use bishop::prelude::Rect;

    #[test]
    fn library_actions_share_the_row_width_with_equal_spacing() {
        let (choose_png, delete_set) = action_button_rects(Rect::new(10.0, 20.0, 300.0, 30.0));

        assert_eq!(choose_png, Rect::new(10.0, 26.0, 145.0, 30.0));
        assert_eq!(delete_set, Rect::new(165.0, 26.0, 145.0, 30.0));
    }

    #[test]
    fn tile_set_delete_confirmation_is_concise_and_mentions_placements() {
        assert_eq!(
            delete_confirmation_message("Grass", 3, 2),
            "Delete Grass? 3 placements · 2 rooms",
        );
        assert_eq!(delete_confirmation_message("Grass", 0, 0), "Delete Grass?");
    }
}
