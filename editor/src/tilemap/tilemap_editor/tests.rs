    use super::*;

    #[test]
    fn upsert_exit_replaces_same_layer_exit_without_touching_other_layer() {
        let position = vec2(4.0, 1.0);
        let mut exits = vec![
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

        upsert_exit(
            &mut exits,
            Exit {
                position,
                direction: ExitDirection::Right,
                layer: RoomLayer::Front,
                target_room_id: None,
            },
        );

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
