pub mod details_module;
pub mod library_module;
mod set_source_preview;

use self::details_module::TilemapDetailsModule;
use self::library_module::TilemapLibraryModule;
use super::collapsible::CollapsiblePropertyModule;
use super::PropertyModule;
use crate::shared::scene_ui::inspector::{InspectorContent, InspectorContext, InspectorOutput};
use crate::tilemap::background_module::BackgroundModule;
use bishop::prelude::*;
use engine_core::game::GameCtxMut;
use engine_core::tiles::{TileDefId, TileRegistry, TileSetId};
use widgets::constants::layout;

const OUTER_PADDING: f32 = 10.0;
const BACKGROUND_SECTION_HEIGHT: f32 = 70.0;

#[derive(Clone, Debug, Default)]
pub(super) struct TilemapPaneState {
    pub(super) selected_set_id: Option<TileSetId>,
    pub(super) selected_tile_id: Option<TileDefId>,
    pub(super) brush_tile_id: Option<TileDefId>,
    pub(super) pending_select_newest_set: bool,
    pub(super) pending_delete_set: Option<TileSetId>,
}

pub(super) fn sorted_tile_set_ids(tile_registry: &TileRegistry) -> Vec<TileSetId> {
    let mut set_ids: Vec<_> = tile_registry.iter_sets().map(|(id, _)| id).collect();
    set_ids.sort_by_key(|id| id.0);
    set_ids
}

impl TilemapPaneState {
    fn select_set(&mut self, tile_registry: &TileRegistry, set_id: TileSetId) {
        let Some(set) = tile_registry.get_set(set_id) else {
            return;
        };
        self.selected_set_id = Some(set_id);
        self.selected_tile_id = set.tile_ids.first().copied();
    }

    fn select_entry(&mut self, tile_registry: &TileRegistry, tile_id: TileDefId) {
        let Some(set_id) = tile_registry.set_for_definition(tile_id).map(|set| set.id) else {
            return;
        };
        self.selected_set_id = Some(set_id);
        self.selected_tile_id = Some(tile_id);
    }

    fn set_brush_entry(&mut self, tile_registry: &TileRegistry, tile_id: TileDefId) {
        if tile_registry.set_for_definition(tile_id).is_some() {
            self.brush_tile_id = Some(tile_id);
        }
    }

    fn reconcile(&mut self, tile_registry: &TileRegistry) {
        let set_ids = sorted_tile_set_ids(tile_registry);
        if set_ids.is_empty() {
            self.selected_set_id = None;
            self.selected_tile_id = None;
            self.brush_tile_id = None;
            self.pending_select_newest_set = false;
            self.pending_delete_set = None;
            return;
        }

        if self.pending_delete_set.is_some_and(|set_id| tile_registry.get_set(set_id).is_none()) {
            self.pending_delete_set = None;
        }

        if self.pending_select_newest_set {
            if let Some(newest_set_id) = set_ids.last().copied() {
                self.select_set(tile_registry, newest_set_id);
                self.brush_tile_id = self.selected_tile_id;
            }
            self.pending_select_newest_set = false;
            return;
        }

        if self
            .selected_set_id
            .is_none_or(|set_id| tile_registry.get_set(set_id).is_none())
        {
            self.select_set(tile_registry, set_ids[0]);
        }

        let Some(selected_set_id) = self.selected_set_id else {
            return;
        };
        let selected_entry_is_valid = self
            .selected_tile_id
            .and_then(|tile_id| tile_registry.set_for_definition(tile_id))
            .is_some_and(|set| set.id == selected_set_id);
        if !selected_entry_is_valid {
            self.selected_tile_id = tile_registry
                .get_set(selected_set_id)
                .and_then(|set| set.tile_ids.first().copied());
        }

        let brush_is_valid = self
            .brush_tile_id
            .is_some_and(|tile_id| tile_registry.set_for_definition(tile_id).is_some());
        if !brush_is_valid {
            self.brush_tile_id = self.selected_tile_id;
        }
    }
}

/// Inspector content for tilemap authoring in room tile mode.
pub struct TilemapProperties {
    state: TilemapPaneState,
    library: CollapsiblePropertyModule<TilemapPaneState, TilemapLibraryModule>,
    details: CollapsiblePropertyModule<TilemapPaneState, TilemapDetailsModule>,
    background: BackgroundModule,
}

impl TilemapProperties {
    pub fn new() -> Self {
        Self {
            state: TilemapPaneState::default(),
            library: CollapsiblePropertyModule::new(TilemapLibraryModule::new()),
            details: CollapsiblePropertyModule::new(TilemapDetailsModule::new()),
            background: BackgroundModule::new(),
        }
    }

    pub(crate) fn selected_brush_id(&self) -> Option<TileDefId> {
        self.state.brush_tile_id
    }

    /// Selects a valid picked definition as the palette entry and active brush.
    pub(crate) fn select_picked_tile(
        &mut self,
        tile_registry: &TileRegistry,
        tile_id: Option<TileDefId>,
    ) {
        let Some(tile_id) = tile_id else {
            return;
        };
        let Some(set_id) = tile_registry.set_for_definition(tile_id).map(|set| set.id) else {
            return;
        };

        self.state.selected_set_id = Some(set_id);
        self.state.selected_tile_id = Some(tile_id);
        self.state.brush_tile_id = Some(tile_id);
        self.state.pending_select_newest_set = false;
    }

    /// Collapses tilemap properties and nested component modules.
    pub fn collapse_all(&mut self) {
        self.library.set_expanded(false);
        self.details.set_expanded(false);
        self.details.inner_mut().collapse_all();
    }
}

impl InspectorContent for TilemapProperties {
    fn has_collapsible_modules(&self) -> bool {
        self.library.expansion_state().is_some() || self.details.expansion_state().is_some()
    }

    fn collapse_all(&mut self) {
        TilemapProperties::collapse_all(self);
    }

    fn draw_modules(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        blocked: bool,
        game_ctx: &mut GameCtxMut,
        insp_ctx: &InspectorContext,
    ) -> InspectorOutput {
        self.state.reconcile(game_ctx.tile_registry);

        let mut y = rect.y + OUTER_PADDING;
        let content_x = rect.x + OUTER_PADDING;
        let content_w = rect.w - OUTER_PADDING * 2.0;

        let mut output = InspectorOutput::default();
        if self.library.visible(&self.state, game_ctx) {
            let height = self.library.height();
            let module_rect = Rect::new(content_x, y, content_w, height);
            let previous_expansion = self.library.expansion_state();
            self.library
                .draw(ctx, module_rect, &mut self.state, game_ctx, insp_ctx);
            output.expanded_module_rect =
                self.library.expansion_reveal_rect(previous_expansion, module_rect);
            y += height + layout::WIDGET_SPACING;
        }

        if self.details.visible(&self.state, game_ctx) {
            let height = self.details.height();
            let module_rect = Rect::new(content_x, y, content_w, height);
            let previous_expansion = self.details.expansion_state();
            self.details
                .draw(ctx, module_rect, &mut self.state, game_ctx, insp_ctx);
            if output.expanded_module_rect.is_none() {
                output.expanded_module_rect =
                    self.details.expansion_reveal_rect(previous_expansion, module_rect);
            }
            if output.expanded_module_rect.is_none() {
                output.expanded_module_rect = self.details.inner_mut().take_expanded_module_rect();
            }
            y += height + layout::WIDGET_SPACING;
        }

        if let Some(room) = game_ctx
            .world
            .as_deref_mut()
            .and_then(|world| world.current_room_mut())
        {
            let background_rect = Rect::new(content_x, y, content_w, BACKGROUND_SECTION_HEIGHT);
            self.background
                .draw(ctx, background_rect, &mut room.current_variant_mut().tilemap, blocked);
        }

        output
    }

    fn total_content_height(
        &self,
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> f32 {
        let mut height = OUTER_PADDING;

        if self.library.visible(&self.state, game_ctx) {
            height += self.library.height() + layout::WIDGET_SPACING;
        }

        if self.details.visible(&self.state, game_ctx) {
            height += self.details.height() + layout::WIDGET_SPACING;
        }

        if game_ctx
            .world
            .as_deref()
            .and_then(|world| world.current_room())
            .is_some()
        {
            height += BACKGROUND_SECTION_HEIGHT;
        }

        height + OUTER_PADDING
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::ecs::SpriteId;
    use engine_core::tiles::{TileGrid, TileRegion};

    fn create_grid_set(
        registry: &mut TileRegistry,
        name: &str,
        sprite_id: SpriteId,
        source_width: u32,
    ) -> (TileSetId, Vec<TileDefId>) {
        let grid = TileGrid {
            tile_width: 8,
            tile_height: 8,
            margin_x: 0,
            margin_y: 0,
            spacing_x: 0,
            spacing_y: 0,
        };
        let Ok(set_id) = registry.create_grid_set(name.to_string(), sprite_id, grid, source_width, 8) else {
            panic!("valid grid set should be created");
        };
        let Some(set) = registry.get_set(set_id) else {
            panic!("created set should exist");
        };
        (set_id, set.tile_ids.clone())
    }

    #[test]
    fn tile_palette_when_sets_are_created_then_orders_sets_and_entries_deterministically() {
        let mut registry = TileRegistry::default();
        let (first_set, first_entries) = create_grid_set(&mut registry, "First", SpriteId(1), 8);
        let (second_set, second_entries) = create_grid_set(&mut registry, "Second", SpriteId(2), 16);

        assert_eq!(sorted_tile_set_ids(&registry), vec![first_set, second_set]);
        assert_eq!(
            registry.get_set(first_set).map(|set| set.tile_ids.as_slice()),
            Some(first_entries.as_slice())
        );
        assert_eq!(
            registry.get_set(second_set).map(|set| set.tile_ids.as_slice()),
            Some(second_entries.as_slice())
        );
        let Some(set) = registry.get_set(second_set) else {
            panic!("second set should exist");
        };
        assert_eq!(set.region_for(second_entries[0]), Some(TileRegion { x: 0, y: 0, width: 8, height: 8 }));
        assert_eq!(set.region_for(second_entries[1]), Some(TileRegion { x: 8, y: 0, width: 8, height: 8 }));
    }

    #[test]
    fn tile_palette_when_entry_is_selected_then_active_brush_stays_independent() {
        let mut registry = TileRegistry::default();
        let (_, first_entries) = create_grid_set(&mut registry, "First", SpriteId(1), 16);
        let (_, second_entries) = create_grid_set(&mut registry, "Second", SpriteId(2), 8);
        let mut state = TilemapPaneState::default();

        state.set_brush_entry(&registry, second_entries[0]);
        state.select_entry(&registry, first_entries[1]);

        assert_eq!(state.selected_tile_id, Some(first_entries[1]));
        assert_eq!(state.brush_tile_id, Some(second_entries[0]));
    }

    #[test]
    fn tilemap_picker_selects_the_owning_set_entry_and_active_brush_together() {
        let mut registry = TileRegistry::default();
        let (first_set, first_entries) = create_grid_set(&mut registry, "First", SpriteId(1), 16);
        let (second_set, second_entries) = create_grid_set(&mut registry, "Second", SpriteId(2), 8);
        let mut properties = TilemapProperties::new();
        properties.state.selected_set_id = Some(first_set);
        properties.state.selected_tile_id = Some(first_entries[1]);
        properties.state.brush_tile_id = Some(first_entries[0]);

        properties.select_picked_tile(&registry, Some(second_entries[0]));

        assert_eq!(properties.state.selected_set_id, Some(second_set));
        assert_eq!(properties.state.selected_tile_id, Some(second_entries[0]));
        assert_eq!(properties.state.brush_tile_id, Some(second_entries[0]));
    }

    #[test]
    fn tilemap_picker_without_a_definition_leaves_palette_and_brush_unchanged() {
        let mut registry = TileRegistry::default();
        let (set_id, entries) = create_grid_set(&mut registry, "Existing", SpriteId(1), 16);
        let mut properties = TilemapProperties::new();
        properties.state.selected_set_id = Some(set_id);
        properties.state.selected_tile_id = Some(entries[1]);
        properties.state.brush_tile_id = Some(entries[0]);

        properties.select_picked_tile(&registry, None);

        assert_eq!(properties.state.selected_set_id, Some(set_id));
        assert_eq!(properties.state.selected_tile_id, Some(entries[1]));
        assert_eq!(properties.state.brush_tile_id, Some(entries[0]));
    }

    #[test]
    fn tilemap_picker_rejects_unowned_definition_without_changing_palette_or_brush() {
        let mut registry = TileRegistry::default();
        let (set_id, entries) = create_grid_set(&mut registry, "Existing", SpriteId(1), 16);
        let mut properties = TilemapProperties::new();
        properties.state.selected_set_id = Some(set_id);
        properties.state.selected_tile_id = Some(entries[1]);
        properties.state.brush_tile_id = Some(entries[0]);

        properties.select_picked_tile(&registry, Some(TileDefId(usize::MAX)));

        assert_eq!(properties.state.selected_set_id, Some(set_id));
        assert_eq!(properties.state.selected_tile_id, Some(entries[1]));
        assert_eq!(properties.state.brush_tile_id, Some(entries[0]));
    }

    #[test]
    fn tile_palette_when_selected_set_or_entry_is_removed_then_reconciles_state() {
        let mut registry = TileRegistry::default();
        let (first_set, first_entries) = create_grid_set(&mut registry, "First", SpriteId(1), 16);
        let (second_set, second_entries) = create_grid_set(&mut registry, "Second", SpriteId(2), 8);
        let mut state = TilemapPaneState {
            selected_set_id: Some(first_set),
            selected_tile_id: Some(first_entries[1]),
            brush_tile_id: Some(second_entries[0]),
            ..Default::default()
        };

        registry.remove(first_entries[1]);
        state.reconcile(&registry);
        assert_eq!(state.selected_set_id, Some(first_set));
        assert_eq!(state.selected_tile_id, Some(first_entries[0]));
        assert_eq!(state.brush_tile_id, Some(second_entries[0]));

        registry.remove_set(first_set);
        state.reconcile(&registry);
        assert_eq!(state.selected_set_id, Some(second_set));
        assert_eq!(state.selected_tile_id, Some(second_entries[0]));
        assert_eq!(state.brush_tile_id, Some(second_entries[0]));
    }

    #[test]
    fn tile_palette_when_new_set_is_created_then_selects_it_and_uses_first_entry_as_brush() {
        let mut registry = TileRegistry::default();
        create_grid_set(&mut registry, "First", SpriteId(1), 8);
        let (newest_set, entries) = create_grid_set(&mut registry, "Newest", SpriteId(2), 16);
        let mut state = TilemapPaneState {
            pending_select_newest_set: true,
            ..Default::default()
        };

        state.reconcile(&registry);

        assert_eq!(state.selected_set_id, Some(newest_set));
        assert_eq!(state.selected_tile_id, Some(entries[0]));
        assert_eq!(state.brush_tile_id, Some(entries[0]));
        assert!(!state.pending_select_newest_set);
    }

    #[test]
    fn tile_palette_when_registry_is_empty_then_clears_selection_and_brush() {
        let registry = TileRegistry::default();
        let mut state = TilemapPaneState {
            selected_set_id: Some(TileSetId(1)),
            selected_tile_id: Some(TileDefId(1)),
            brush_tile_id: Some(TileDefId(1)),
            pending_select_newest_set: true,
            pending_delete_set: Some(TileSetId(1)),
        };

        state.reconcile(&registry);

        assert_eq!(state.selected_set_id, None);
        assert_eq!(state.selected_tile_id, None);
        assert_eq!(state.brush_tile_id, None);
        assert_eq!(state.pending_delete_set, None);
        assert!(!state.pending_select_newest_set);
    }

    #[test]
    fn collapse_all_collapses_library_and_details_modules() {
        let mut properties = TilemapProperties::new();

        properties.collapse_all();

        assert_eq!(properties.library.expansion_state(), Some(false));
        assert_eq!(properties.details.expansion_state(), Some(false));
    }
}
