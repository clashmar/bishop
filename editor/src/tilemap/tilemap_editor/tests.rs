    use super::*;
    use crate::app::EditorMode;
    use crate::editor_global::{apply_pending_commands, with_editor};
    use crate::test_utils::setup_editor;
    use engine_core::ecs::{CurrentRoom, Ecs, TilePlacement};

    #[test]
    fn upsert_exit_replaces_same_layer_exit_without_touching_other_layer() {
        let position = vec2(4.0, 1.0);
        let original = vec![
            Exit {
                position,
                direction: ExitDirection::Right,
                layer: RoomLayer::Front,
                target_room_id: Some(RoomId(9)),
            },
            Exit {
                position,
                direction: ExitDirection::Right,
                layer: RoomLayer::Back,
                target_room_id: Some(RoomId(7)),
            },
        ];
        let exits = edit_room_exits(
            &original,
            Exit {
                position,
                direction: ExitDirection::Right,
                layer: RoomLayer::Front,
                target_room_id: None,
            },
            TilemapTool::Paint,
        )
        .expect("paint should replace the same-layer exit");

        assert_eq!(
            exits,
            vec![
                Exit {
                    position,
                    direction: ExitDirection::Right,
                    layer: RoomLayer::Back,
                    target_room_id: Some(RoomId(7)),
                },
                Exit {
                    position,
                    direction: ExitDirection::Right,
                    layer: RoomLayer::Front,
                    target_room_id: None,
                },
            ]
        );
    }

    #[test]
    fn sync_adjacent_exits_preserves_layer_metadata() {
        let adjacent = [RoomFacingExit {
            world_grid_position: vec2(4.0, 1.0),
            direction: ExitDirection::Right,
            layer: RoomLayer::Back,
        }];
        let mut editor = TileMapEditor::new();

        editor.sync_adjacent_exits(&adjacent);

        assert_eq!(editor.adjacent_exits, adjacent.to_vec());
    }

    #[test]
    fn active_layer_filters_adjacent_exit_visibility() {
        let mut editor = TileMapEditor::new();
        editor.sync_adjacent_exits(&[
            RoomFacingExit {
                world_grid_position: vec2(4.0, 1.0),
                direction: ExitDirection::Right,
                layer: RoomLayer::Front,
            },
            RoomFacingExit {
                world_grid_position: vec2(5.0, 1.0),
                direction: ExitDirection::Right,
                layer: RoomLayer::Back,
            },
        ]);

        editor.active_layer = RoomLayer::Back;

        assert_eq!(
            editor
                .adjacent_exits
                .iter()
                .filter(|exit| exit.layer == editor.active_layer)
                .copied()
                .collect::<Vec<_>>(),
            vec![RoomFacingExit {
                world_grid_position: vec2(5.0, 1.0),
                direction: ExitDirection::Right,
                layer: RoomLayer::Back,
            }]
        );
    }

    #[test]
    fn tool_state_defaults_to_paint_and_only_enables_picker_in_tiles_mode() {
        use super::interactions::{TilemapTool, TilemapToolState};

        let state = TilemapToolState::default();
        assert_eq!(state.active_tool(), TilemapTool::Paint);
        assert!(TilemapTool::Paint.is_available_in(TilemapEditorMode::Tiles));
        assert!(TilemapTool::Erase.is_available_in(TilemapEditorMode::Tiles));
        assert!(TilemapTool::Paint.is_available_in(TilemapEditorMode::Exits));
        assert!(TilemapTool::Erase.is_available_in(TilemapEditorMode::Exits));
        assert!(TilemapTool::Pick.is_available_in(TilemapEditorMode::Tiles));
        assert!(!TilemapTool::Pick.is_available_in(TilemapEditorMode::Exits));
    }

    #[test]
    fn tool_state_resets_pick_on_exit_mode() {
        use super::interactions::{TilemapTool, TilemapToolState};

        let mut state = TilemapToolState::default();
        state.select(TilemapTool::Erase, TilemapEditorMode::Tiles);
        state.select(TilemapTool::Pick, TilemapEditorMode::Tiles);
        assert_eq!(state.active_tool(), TilemapTool::Pick);

        state.set_mode(TilemapEditorMode::Exits);
        assert_eq!(state.active_tool(), TilemapTool::Paint);
    }

    #[test]
    fn stroke_click_creates_a_single_paint_change() {
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(7)),
        )
        .expect("paint stroke should begin with a brush");

        stroke.sample((2, 3), |_| None);
        let (_, _, changes) = stroke.finish();

        assert_eq!(
            changes,
            vec![TilePlacementChange {
                cell: (2, 3),
                before: None,
                after: Some(TilePlacement::new(TileDefId(7), 2, 3)),
            }]
        );
    }

    #[test]
    fn stroke_records_each_visited_cell_once() {
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(4)),
        )
        .expect("paint stroke should begin with a brush");

        stroke.sample((1, 1), |_| None);
        stroke.sample((2, 1), |_| None);
        stroke.sample((3, 1), |_| None);
        let (_, _, changes) = stroke.finish();

        assert_eq!(
            changes.iter().map(|change| change.cell).collect::<Vec<_>>(),
            vec![(1, 1), (2, 1), (3, 1)]
        );
    }

    #[test]
    fn stroke_rasterizes_cells_between_fast_pointer_samples() {
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(4)),
        )
        .expect("paint stroke should begin with a brush");

        stroke.sample((0, 0), |_| None);
        stroke.sample((4, 2), |_| None);
        let (_, _, changes) = stroke.finish();

        assert_eq!(
            changes.iter().map(|change| change.cell).collect::<Vec<_>>(),
            vec![(0, 0), (1, 1), (2, 1), (3, 2), (4, 2)]
        );
    }

    #[test]
    fn stroke_breaks_interpolation_when_leaving_canvas_without_splitting_the_stroke() {
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(4)),
        )
        .expect("paint stroke should begin with a brush");

        stroke.sample((1, 1), |_| None);
        stroke.break_path();
        stroke.sample((4, 1), |_| None);
        let (_, _, changes) = stroke.finish();

        assert_eq!(
            changes.iter().map(|change| change.cell).collect::<Vec<_>>(),
            vec![(1, 1), (4, 1)]
        );
    }

    #[test]
    fn stroke_revisiting_a_cell_keeps_its_first_snapshot() {
        let original = TilePlacement::new(TileDefId(2), 2, 2);
        let later = TilePlacement::new(TileDefId(3), 2, 2);
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Erase,
            None,
        )
        .expect("erase stroke should begin without a brush");
        let lookup_count = std::cell::Cell::new(0);

        stroke.sample((2, 2), |_| {
            lookup_count.set(lookup_count.get() + 1);
            Some(original)
        });
        stroke.sample((2, 2), |_| {
            lookup_count.set(lookup_count.get() + 1);
            Some(later)
        });
        let (_, _, changes) = stroke.finish();

        assert_eq!(lookup_count.get(), 1);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].before, Some(original));
        assert_eq!(changes[0].after, None);
    }

    #[test]
    fn stroke_erase_records_none_as_the_after_placement() {
        let existing = TilePlacement::new(TileDefId(2), 4, 5);
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Back,
            TilemapTool::Erase,
            None,
        )
        .expect("erase stroke should begin without a brush");

        stroke.sample((4, 5), |_| Some(existing));
        let (room_id, layer, changes) = stroke.finish();

        assert_eq!(room_id, RoomId(1));
        assert_eq!(layer, RoomLayer::Back);
        assert_eq!(changes[0].before, Some(existing));
        assert_eq!(changes[0].after, None);
    }

    #[test]
    fn stroke_filters_identical_paint_and_empty_erase() {
        let existing = TilePlacement::new(TileDefId(8), 1, 0);
        let mut paint = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(8)),
        )
        .expect("paint stroke should begin with a brush");
        paint.sample((1, 0), |_| Some(existing));
        assert!(paint.finish().2.is_empty());

        let mut erase = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Erase,
            None,
        )
        .expect("erase stroke should begin without a brush");
        erase.sample((1, 0), |_| None);
        assert!(erase.finish().2.is_empty());
    }

    #[test]
    fn stroke_keeps_tool_and_brush_captured_at_start() {
        let mut tool_state = TilemapToolState::default();
        tool_state.select(TilemapTool::Paint, TilemapEditorMode::Tiles);
        let mut selected_brush = TileDefId(7);
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            tool_state.active_tool(),
            Some(selected_brush),
        )
        .expect("paint stroke should begin with a brush");
        tool_state.select(TilemapTool::Erase, TilemapEditorMode::Tiles);
        selected_brush = TileDefId(9);

        stroke.sample((3, 4), |_| None);
        let (_, _, changes) = stroke.finish();

        assert_eq!(tool_state.active_tool(), TilemapTool::Erase);
        assert_eq!(selected_brush, TileDefId(9));
        assert_eq!(changes[0].after, Some(TilePlacement::new(TileDefId(7), 3, 4)));
    }

    #[test]
    fn stroke_release_after_ui_break_commits_only_collected_cells() {
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(4)),
        )
        .expect("paint stroke should begin with a brush");

        stroke.sample((0, 0), |_| None);
        stroke.break_path();
        let (_, _, changes) = stroke.finish();

        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].cell, (0, 0));
    }

    #[test]
    fn stroke_cancels_on_mode_or_room_reset() {
        let stroke = || {
            TileStrokeState::new(
                RoomId(1),
                RoomLayer::Front,
                TilemapTool::Paint,
                Some(TileDefId(1)),
            )
            .expect("paint stroke should begin with a brush")
        };

        let mut mode_editor = TileMapEditor::new();
        mode_editor.active_stroke = Some(stroke());
        mode_editor.set_mode(TilemapEditorMode::Exits);
        assert!(mode_editor.active_stroke.is_none());

        let mut room_editor = TileMapEditor::new();
        room_editor.active_stroke = Some(stroke());
        room_editor.cancel_stroke_if_room_changed(RoomId(2));
        assert!(room_editor.active_stroke.is_none());

        room_editor.active_stroke = Some(stroke());
        room_editor.reset();
        assert!(room_editor.active_stroke.is_none());
    }

    #[test]
    fn stroke_does_not_start_from_a_mouse_down_that_began_over_ui() {
        assert!(!can_start_tile_stroke(true, true, false));
        assert!(!can_start_tile_stroke(true, false, true));
        assert!(can_start_tile_stroke(true, false, false));
        assert!(!can_start_tile_stroke(false, false, false));
    }

    #[test]
    fn erase_stroke_preview_includes_pending_removal_before_commit() {
        let existing = TilePlacement::new(TileDefId(2), 4, 5);
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Erase,
            None,
        )
        .expect("erase stroke should begin without a brush");
        stroke.sample((4, 5), |_| Some(existing));
        let mut editor = TileMapEditor::new();
        editor.active_stroke = Some(stroke);

        let preview = editor.stroke_preview_changes(RoomId(1), RoomLayer::Front);

        assert_eq!(preview.map(|changes| changes.len()), Some(1));
        assert_eq!(
            preview
                .and_then(|changes| changes.first())
                .map(|change| change.after),
            Some(None)
        );
    }

    #[test]
    fn stroke_exposes_pending_paint_cells_before_commit() {
        let mut stroke = TileStrokeState::new(
            RoomId(1),
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(6)),
        )
        .expect("paint stroke should begin with a brush");

        stroke.sample((1, 2), |_| None);
        stroke.sample((2, 2), |_| None);

        assert_eq!(
            stroke
                .preview_changes()
                .iter()
                .map(|change| change.after)
                .collect::<Vec<_>>(),
            vec![
                Some(TilePlacement::new(TileDefId(6), 1, 2)),
                Some(TilePlacement::new(TileDefId(6), 2, 2)),
            ]
        );
    }

    #[test]
    fn erase_stroke_preview_survives_release_until_the_command_is_applied() {
        let _ctx = setup_editor("tilemap_erase_stroke_release_preview");
        let room_id = with_editor(|editor| {
            let world_id = editor.game.current_world_id.expect("world should exist");
            let room_id = editor
                .game
                .current_world()
                .rooms()
                .first()
                .expect("room should exist")
                .id;
            editor.mode = EditorMode::Room(room_id);
            editor.cur_world_id = Some(world_id);
            editor.cur_room_id = Some(room_id);
            room_id
        });
        let existing = TilePlacement::new(TileDefId(7), 2, 3);
        let mut stroke = TileStrokeState::new(
            room_id,
            RoomLayer::Front,
            TilemapTool::Erase,
            None,
        )
        .expect("erase stroke should begin without a brush");
        stroke.sample((2, 3), |_| Some(existing));
        let mut editor = TileMapEditor::new();
        editor.active_stroke = Some(stroke);

        editor.finish_tile_stroke();

        let preview = editor.stroke_preview_changes(room_id, RoomLayer::Front);
        assert!(preview.is_some_and(|changes| changes[0].after.is_none()));
    }

    #[test]
    fn stroke_preview_survives_release_until_the_command_is_applied() {
        let _ctx = setup_editor("tilemap_stroke_release_preview");
        let room_id = with_editor(|editor| {
            let world_id = editor.game.current_world_id.expect("world should exist");
            let room_id = editor
                .game
                .current_world()
                .rooms()
                .first()
                .expect("room should exist")
                .id;
            editor.mode = EditorMode::Room(room_id);
            editor.cur_world_id = Some(world_id);
            editor.cur_room_id = Some(room_id);
            room_id
        });
        let expected = TilePlacement::new(TileDefId(7), 2, 3);
        let mut stroke = TileStrokeState::new(
            room_id,
            RoomLayer::Front,
            TilemapTool::Paint,
            Some(TileDefId(7)),
        )
        .expect("paint stroke should begin with a brush");
        stroke.sample((2, 3), |_| None);
        let mut editor = TileMapEditor::new();
        editor.active_stroke = Some(stroke);

        editor.finish_tile_stroke();

        assert!(editor.released_stroke_preview.is_some());
        apply_pending_commands();
        with_editor(|editor| {
            assert_eq!(
                editor
                    .game
                    .ecs
                    .tile_placement_at(room_id, RoomLayer::Front, 2, 3),
                Some(expected)
            );
        });

        editor.clear_released_stroke_preview();
        assert!(editor.released_stroke_preview.is_none());
    }

    #[test]
    fn exit_erase_removes_only_the_active_layer_exit() {
        let position = Vec2::new(4.0, 1.0);
        let front = Exit {
            position,
            direction: ExitDirection::Right,
            layer: RoomLayer::Front,
            target_room_id: Some(RoomId(9)),
        };
        let back = Exit {
            layer: RoomLayer::Back,
            ..front
        };

        let updated = edit_room_exits(&[front, back], front, TilemapTool::Erase)
            .expect("erase should remove the active-layer exit");

        assert_eq!(updated, vec![back]);
    }

    #[test]
    fn exit_edit_returns_none_for_noop_and_pick_actions() {
        let exit = Exit {
            position: Vec2::new(4.0, 1.0),
            direction: ExitDirection::Right,
            layer: RoomLayer::Front,
            target_room_id: None,
        };

        assert!(edit_room_exits(&[exit], exit, TilemapTool::Paint).is_none());
        assert!(edit_room_exits(&[], exit, TilemapTool::Erase).is_none());
        assert!(edit_room_exits(&[], exit, TilemapTool::Pick).is_none());
    }

    #[test]
    fn exit_paint_and_erase_are_triggered_only_by_left_press() {
        assert!(!should_edit_exit_with_left_press(TilemapTool::Paint, false));
        assert!(!should_edit_exit_with_left_press(TilemapTool::Erase, false));
        assert!(should_edit_exit_with_left_press(TilemapTool::Paint, true));
        assert!(should_edit_exit_with_left_press(TilemapTool::Erase, true));
        assert!(!should_edit_exit_with_left_press(TilemapTool::Pick, true));
    }

    #[test]
    fn tilemap_picker_returns_a_tile_from_the_requested_layer_and_restores_the_tool() {
        let room_id = RoomId(1);
        let mut ecs = Ecs::default();
        let front = ecs.create_entity().finish();
        ecs.insert_component(front, TilePlacement::new(TileDefId(41), 1, 1));
        ecs.insert_component(front, CurrentRoom::front(room_id));
        let back = ecs.create_entity().finish();
        ecs.insert_component(back, TilePlacement::new(TileDefId(42), 1, 1));
        ecs.insert_component(back, CurrentRoom::new(room_id, RoomLayer::Back));

        let mut tools = TilemapToolState::default();
        tools.select(TilemapTool::Erase, TilemapEditorMode::Tiles);
        tools.select(TilemapTool::Pick, TilemapEditorMode::Tiles);
        assert_eq!(
            pick_tile_at(&mut tools, &ecs, room_id, RoomLayer::Front, (1, 1)),
            Some(TileDefId(41))
        );
        assert_eq!(tools.active_tool(), TilemapTool::Erase);
        tools.select(TilemapTool::Pick, TilemapEditorMode::Tiles);
        assert_eq!(
            pick_tile_at(&mut tools, &ecs, room_id, RoomLayer::Back, (1, 1)),
            Some(TileDefId(42))
        );
        assert_eq!(tools.active_tool(), TilemapTool::Erase);
    }

    #[test]
    fn brush_preview_is_hidden_only_while_pick_is_active() {
        assert!(should_show_tile_brush_preview(
            TilemapEditorMode::Tiles,
            TilemapTool::Paint
        ));
        assert!(should_show_tile_brush_preview(
            TilemapEditorMode::Tiles,
            TilemapTool::Erase
        ));
        assert!(!should_show_tile_brush_preview(
            TilemapEditorMode::Tiles,
            TilemapTool::Pick
        ));
        assert!(!should_show_tile_brush_preview(
            TilemapEditorMode::Exits,
            TilemapTool::Paint
        ));
    }

    #[test]
    fn tilemap_picker_empty_cell_keeps_pick_tool_active() {
        let mut tools = TilemapToolState::default();
        tools.select(TilemapTool::Erase, TilemapEditorMode::Tiles);
        tools.select(TilemapTool::Pick, TilemapEditorMode::Tiles);

        assert_eq!(
            pick_tile_at(&mut tools, &Ecs::default(), RoomId(1), RoomLayer::Front, (0, 0)),
            None
        );
        assert_eq!(tools.active_tool(), TilemapTool::Pick);
    }
