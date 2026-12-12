use super::*;
use engine_core::tiles::apply_tile_definition_to_entity;

fn enter_room_mode() -> RoomId {
    with_editor(|editor| {
        let world_id = editor
            .game
            .current_world_id
            .expect("test editor should have a current world");
        let room_id = editor
            .game
            .current_world()
            .rooms()
            .first()
            .map(|room| room.id)
            .expect("test editor should have a room");
        editor
            .game
            .get_world_mut(world_id)
            .expect("test editor should resolve current world")
            .current_room_id = Some(room_id);
        editor.mode = EditorMode::Room(room_id);
        editor.cur_world_id = Some(world_id);
        editor.cur_room_id = Some(room_id);
        room_id
    })
}

fn two_tile_grid() -> TileGrid {
    TileGrid {
        tile_width: 8,
        tile_height: 8,
        margin_x: 0,
        margin_y: 0,
        spacing_x: 0,
        spacing_y: 0,
    }
}

fn created_set_id() -> TileSetId {
    with_editor(|editor| {
        editor
            .game
            .tile_registry
            .iter_sets()
            .map(|(set_id, _)| set_id)
            .max_by_key(|set_id| set_id.0)
            .expect("tile set should exist")
    })
}

#[test]
fn tile_set_command_when_created_then_undo_and_redo_preserve_ids() {
    let _ctx = setup_editor("tile_set_create_cmd");
    enter_room_mode();

    push_command(Box::new(CreateTileSetCmd::new(
        "Ground".to_string(),
        SpriteId(11),
        two_tile_grid(),
        16,
        8,
    )));
    apply_pending_commands();

    let set_id = created_set_id();
    let tile_ids = with_editor(|editor| {
        editor
            .game
            .tile_registry
            .get_set(set_id)
            .expect("created set should exist")
            .tile_ids
            .clone()
    });
    assert_eq!(tile_ids.len(), 2);

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        assert!(editor.game.tile_registry.get_set(set_id).is_none());
        assert!(tile_ids.iter().all(|tile_id| editor.game.tile_registry.get(*tile_id).is_none()));
    });

    request_redo();
    apply_pending_commands();
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).expect("redo should restore the same set");
        assert_eq!(set.tile_ids, tile_ids);
        assert_eq!(set.name, "Ground");
        assert_eq!(set.sprite_id, SpriteId(11));
    });
}

#[test]
fn tile_set_command_when_updated_then_undo_and_redo_preserve_name_and_entry_components() {
    let _ctx = setup_editor("tile_set_update_cmd");
    enter_room_mode();

    let (set_id, tile_id, entity, before_name, before_definition, after_definition) = with_editor(|editor| {
        let Ok(set_id) = editor.game.tile_registry.create_grid_set(
            "Ground".to_string(),
            SpriteId(2),
            two_tile_grid(),
            16,
            8,
        ) else {
            panic!("tile set should be created");
        };
        let tile_id = editor
            .game
            .tile_registry
            .get_set(set_id)
            .expect("set should exist")
            .tile_ids[0];
        let before_name = editor.game.tile_registry.get_set(set_id).unwrap().name.clone();
        let before_definition = editor.game.tile_registry.get(tile_id).unwrap().clone();
        let after_definition = TileDef {
            sprite_id: SpriteId(2),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        };
        let entity = editor
            .game
            .ecs
            .create_entity()
            .with(TilePlacement::new(tile_id, 3, 4))
            .with_current_room(editor.cur_room_id.expect("room mode should select a room"))
            .finish();
        {
            let mut ctx = editor.game.ctx_mut();
            apply_tile_definition_to_entity(&mut ctx, entity, tile_id);
        }
        (set_id, tile_id, entity, before_name, before_definition, after_definition)
    });

    push_command(Box::new(UpdateTileSetCmd::new(
        set_id,
        before_name,
        "Ground Updated".to_string(),
        vec![(tile_id, before_definition.clone(), after_definition.clone())],
    )));
    apply_pending_commands();
    with_editor(|editor| {
        assert_eq!(editor.game.tile_registry.get_set(set_id).unwrap().name, "Ground Updated");
        assert_eq!(editor.game.tile_registry.get(tile_id).unwrap().components, after_definition.components);
        assert!(editor.game.ecs.get::<Solid>(entity).is_some_and(|solid| solid.0));
    });

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        assert_eq!(editor.game.tile_registry.get_set(set_id).unwrap().name, "Ground");
        assert_eq!(editor.game.tile_registry.get(tile_id).unwrap(), &before_definition);
        assert!(editor.game.ecs.get::<Solid>(entity).is_none());
    });

    request_redo();
    apply_pending_commands();
    with_editor(|editor| {
        assert_eq!(editor.game.tile_registry.get_set(set_id).unwrap().name, "Ground Updated");
        assert_eq!(editor.game.tile_registry.get(tile_id).unwrap(), &after_definition);
        assert!(editor.game.ecs.get::<Solid>(entity).is_some_and(|solid| solid.0));
    });
}

#[test]
fn delete_tile_set_command_when_placements_span_rooms_and_layers_then_undo_restores_all_state() {
    let _ctx = setup_editor("tile_set_delete_cmd");
    let first_room = enter_room_mode();
    let second_room = RoomId(first_room.0 + 1);

    let (set_id, tile_ids, placements) = with_editor(|editor| {
        let Ok(set_id) = editor.game.tile_registry.create_grid_set(
            "Ground".to_string(),
            SpriteId(5),
            two_tile_grid(),
            16,
            8,
        ) else {
            panic!("tile set should be created");
        };
        let tile_ids = editor.game.tile_registry.get_set(set_id).unwrap().tile_ids.clone();
        let first_definition = TileDef {
            sprite_id: SpriteId(5),
            components: vec![tile_definition_component_snapshot(Solid(true))],
        };
        editor.game.tile_registry.replace(tile_ids[0], first_definition);

        let placements = [
            (tile_ids[0], first_room, RoomLayer::Front, 1, 2),
            (tile_ids[1], first_room, RoomLayer::Back, 3, 4),
            (tile_ids[0], second_room, RoomLayer::Front, 5, 6),
        ]
        .into_iter()
        .map(|(tile_id, room_id, layer, grid_x, grid_y)| {
            let entity = editor
                .game
                .ecs
                .create_entity()
                .with(TilePlacement::new(tile_id, grid_x, grid_y))
                .with_current_room_layer(room_id, layer)
                .finish();
            let mut ctx = editor.game.ctx_mut();
            apply_tile_definition_to_entity(&mut ctx, entity, tile_id);
            (entity, tile_id, room_id, layer, grid_x, grid_y)
        })
        .collect::<Vec<_>>();
        (set_id, tile_ids, placements)
    });

    push_command(Box::new(DeleteTileSetCmd::new(set_id)));
    apply_pending_commands();
    with_editor(|editor| {
        assert!(editor.game.tile_registry.get_set(set_id).is_none());
        assert!(tile_ids.iter().all(|tile_id| editor.game.tile_registry.get(*tile_id).is_none()));
        for (entity, _, _, _, _, _) in &placements {
            assert!(editor.game.ecs.get::<TilePlacement>(*entity).is_none());
        }
    });

    request_undo();
    apply_pending_commands();
    with_editor(|editor| {
        let set = editor.game.tile_registry.get_set(set_id).expect("undo should restore the set");
        assert_eq!(set.tile_ids, tile_ids);
        for (entity, tile_id, room_id, layer, grid_x, grid_y) in &placements {
            assert_eq!(editor.game.ecs.get::<TilePlacement>(*entity), Some(&TilePlacement::new(*tile_id, *grid_x, *grid_y)));
            assert_eq!(editor.game.ecs.tile_entity_at(*room_id, *layer, *grid_x, *grid_y), Some(*entity));
            assert!(editor.game.ecs.tile_entities_for_definition(*tile_id).contains(entity));
        }
        assert!(editor.game.ecs.get::<Solid>(placements[0].0).is_some_and(|solid| solid.0));
        assert!(editor.game.ecs.get::<Solid>(placements[2].0).is_some_and(|solid| solid.0));
    });

    request_redo();
    apply_pending_commands();
    with_editor(|editor| {
        assert!(editor.game.tile_registry.get_set(set_id).is_none());
        assert!(placements.iter().all(|(entity, _, _, _, _, _)| editor.game.ecs.get::<TilePlacement>(*entity).is_none()));
    });
}
