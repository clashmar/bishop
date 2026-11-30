use super::{sorted_tile_ids, TilemapPaneState};
use crate::commands::tilemap::{CreateTileSetCmd, DeleteTileSetCmd};
use crate::editor_global::push_command;
use crate::shared::scene_ui::inspector::InspectorContext;
use bishop::prelude::*;
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::ecs::CurrentRoom;
use engine_core::game::GameCtxMut;
use engine_core::storage::assets_folder;
use engine_core::theme::with_theme;
use engine_core::tiles::TileGrid;
use engine_core::worlds::RoomId;
use std::collections::{BTreeSet, HashSet};
use widgets::constants::{colors, layout};
use widgets::*;

const ACTIONS_HEIGHT: f32 = layout::DEFAULT_FIELD_HEIGHT;
const ACTIONS_GAP: f32 = layout::WIDGET_SPACING;
const ROW_HEIGHT: f32 = 40.0;
const ROW_GAP: f32 = 6.0;
const PREVIEW_SIZE: f32 = 28.0;
const BRUSH_BUTTON_WIDTH: f32 = 72.0;
const CONFIRM_HEIGHT: f32 = layout::DEFAULT_FIELD_HEIGHT * 2.0 + layout::WIDGET_SPACING;

/// Tile-library module for selecting, creating, and deleting tile definitions.
pub struct TilemapLibraryModule {
    row_count: usize,
    confirmation_height: f32,
}

impl TilemapLibraryModule {
    pub fn new() -> Self {
        Self {
            row_count: 1,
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
        let tile_ids = sorted_tile_ids(game_ctx.tile_registry);
        self.row_count = tile_ids.len().max(1);

        let create_rect = Rect::new(rect.x, rect.y, 110.0, ACTIONS_HEIGHT);
        if Button::new(create_rect, "Create Set").show(ctx) {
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
                    let name = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("Tile Set")
                        .to_string();
                    push_command(Box::new(CreateTileSetCmd::new(
                        name,
                        sprite_id,
                        TileGrid {
                            tile_width: source_width,
                            tile_height: source_height,
                            margin_x: 0,
                            margin_y: 0,
                            spacing_x: 0,
                            spacing_y: 0,
                        },
                        source_width,
                        source_height,
                    )));
                    state.pending_select_newest = true;
                }
            }
        }

        let delete_rect = Rect::new(
            create_rect.x + create_rect.w + layout::WIDGET_SPACING,
            create_rect.y,
            95.0,
            ACTIONS_HEIGHT,
        );
        if Button::new(delete_rect, "Delete Set")
            .blocked(state.selected_tile_id.is_none())
            .show(ctx)
        {
            state.pending_delete_set = state
                .selected_tile_id
                .and_then(|tile_id| game_ctx.tile_registry.set_for_definition(tile_id))
                .map(|set| set.id);
        }

        let mut y = rect.y + ACTIONS_HEIGHT + ACTIONS_GAP;
        self.confirmation_height = 0.0;
        if let Some(set_id) = state.pending_delete_set {
            if let Some(set) = game_ctx.tile_registry.get_set(set_id) {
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
        if tile_ids.is_empty() {
            ctx.draw_text(
                "No tile sets yet",
                rect.x,
                y + 20.0,
                layout::DEFAULT_FONT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            return;
        }

        for tile_id in tile_ids {
            let Some(set) = game_ctx.tile_registry.set_for_definition(tile_id) else {
                continue;
            };
            let Some(source) = set.region_for(tile_id).map(|region| region.to_source_rect()) else {
                continue;
            };
            let sprite_id = set.sprite_id;

            let row_rect = Rect::new(rect.x, y, rect.w, ROW_HEIGHT);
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
                state.selected_tile_id = Some(tile_id);
                state.brush_tile_id = Some(tile_id);
            }

            if Button::new(
                brush_rect,
                if brush_selected { "Using" } else { "Brush" },
            )
            .show(ctx)
            {
                state.selected_tile_id = Some(tile_id);
                state.brush_tile_id = Some(tile_id);
            }

            let preview_rect = Rect::new(row_rect.x + 6.0, row_rect.y + 6.0, PREVIEW_SIZE, PREVIEW_SIZE);
            let texture = game_ctx
                .sprite_manager
                .get_texture_from_id(ctx, sprite_id);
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
            ctx.draw_text(
                &format!("Sprite {}", sprite_id.0),
                preview_rect.x + PREVIEW_SIZE + 8.0,
                row_rect.y + 31.0,
                layout::FIELD_TEXT_SIZE_16,
                Color::new(0.8, 0.8, 0.8, 1.0),
            );

            y += ROW_HEIGHT + ROW_GAP;
        }
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        let list_height = if self.row_count == 0 {
            ROW_HEIGHT
        } else {
            self.row_count as f32 * ROW_HEIGHT + (self.row_count.saturating_sub(1)) as f32 * ROW_GAP
        };

        InspectorBodyLayout::new()
            .block(ACTIONS_HEIGHT)
            .gap(ACTIONS_GAP)
            .block(self.confirmation_height)
            .gap(if self.confirmation_height > 0.0 { ACTIONS_GAP } else { 0.0 })
            .block(list_height)
    }

    fn title(&self) -> &str {
        "Library"
    }
}
