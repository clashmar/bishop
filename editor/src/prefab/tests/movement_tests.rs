use super::*;
use bishop::prelude::vec2;
use crate::gui::inspector::collider_module::edit::{clear_collider_edit, toggle_collider_edit};
use crate::gui::inspector::interactable_module::edit::{clear_interactable_edit, toggle_interactable_edit};
use crate::gui::inspector::occluder_module::edit::{clear_occluder_edit, toggle_occluder_edit};
use crate::prefab::prefab_editor::PREFAB_EDITOR_GRID_SIZE;

#[test]
fn prefab_child_keyboard_move_updates_position_and_supports_undo_redo() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("prefab_child_keyboard_move");
    let (mut editor, _, prefab_id, _) = make_prefab_session_editor(&test_game);
    let child = add_prefab_child_entity(&mut editor, Vec2::new(12.0, 18.0));
    let _guard = EditorServicesGuard::install(editor);

    with_editor(|editor| {
        let stage = editor.prefab_stage.as_mut().unwrap();
        let prefab_editor = editor.prefab_editor.as_mut().unwrap();
        prefab_editor.set_selected_entity(Some(child));
        prefab_editor.move_selected_entities_by(&mut stage.ecs, Vec2::new(1.0, 0.0));
    });
    apply_pending_commands();

    with_editor(|editor| {
        let stage = editor.prefab_stage.as_mut().unwrap();
        assert_eq!(
            stage
                .ecs
                .get::<Transform>(child)
                .map(|transform| transform.position),
            Some(Vec2::new(13.0, 18.0))
        );

        let staged_prefab = stage.with_game_ctx_mut(|prefab_ctx| {
            editor
                .prefab_editor
                .as_mut()
                .unwrap()
                .staged_prefab_state(prefab_ctx)
        });
        let StagedPrefabState::PrefabAsset(prefab) = staged_prefab else {
            panic!("expected prefab asset state");
        };
        let child_node = prefab
            .nodes
            .iter()
            .find(|node| node.node_id != prefab.root_node_id)
            .expect("child node should exist");
        let child_transform = child_node
            .components
            .iter()
            .find(|component| component.type_name == Transform::TYPE_NAME)
            .expect("child transform should be captured");
        assert!(child_transform.ron.contains("position:(13.0,18.0)"));
    });

    request_undo();
    apply_pending_commands();

    with_editor(|editor| {
        let stage = editor.prefab_stage.as_ref().unwrap();
        assert_eq!(
            stage
                .ecs
                .get::<Transform>(child)
                .map(|transform| transform.position),
            Some(Vec2::new(12.0, 18.0))
        );
    });

    request_redo();
    apply_pending_commands();

    with_editor(|editor| {
        let stage = editor.prefab_stage.as_ref().unwrap();
        assert_eq!(
            stage
                .ecs
                .get::<Transform>(child)
                .map(|transform| transform.position),
            Some(Vec2::new(13.0, 18.0))
        );
        assert_eq!(editor.mode, EditorMode::Prefab(prefab_id));
    });
}

#[test]
fn prefab_collider_handle_click_starts_handle_drag() {
    let mut editor = PrefabEditor::new(
        PrefabId(1),
        "Prefab".to_string(),
        StagedPrefabState::Empty,
        PrefabRoomSyncState {
            staged_prefab: StagedPrefabState::Empty,
            linked_instance_snapshots: Vec::new(),
        },
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            pivot: Pivot::TopLeft,
            ..Default::default()
        })
        .with(Collider::default())
        .finish();
    editor.set_selected_entity(Some(entity));
    clear_collider_edit(entity);
    assert!(toggle_collider_edit(entity));

    let collider = ecs.get::<Collider>(entity).unwrap();
    let handle = crate::gui::inspector::collider_module::edit::compute_handles(
        Vec2::ZERO,
        Pivot::TopLeft,
        &collider.static_data(),
        PREFAB_EDITOR_GRID_SIZE,
    )
    .last()
    .unwrap()
    .rect;
    let mouse_world = vec2(handle.x + handle.w * 0.5, handle.y + handle.h * 0.5);

    assert!(editor.try_begin_active_bounds_drag(&ecs, mouse_world));
    assert!(editor.drag_state.collider_drag.dragging);
    assert!(!editor.drag_state.dragging);
}

#[test]
fn prefab_occluder_handle_click_starts_geometry_drag() {
    let mut editor = PrefabEditor::new(
        PrefabId(1),
        "Prefab".to_string(),
        StagedPrefabState::Empty,
        PrefabRoomSyncState {
            staged_prefab: StagedPrefabState::Empty,
            linked_instance_snapshots: Vec::new(),
        },
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform {
            pivot: Pivot::TopLeft,
            ..Default::default()
        })
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 16.0,
                    height: 16.0,
                },
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .finish();
    editor.set_selected_entity(Some(entity));
    clear_occluder_edit(entity);
    assert!(toggle_occluder_edit(entity));

    let handle = crate::room::shape_geometry_edit::compute_handles(
        Vec2::ZERO,
        Pivot::TopLeft,
        crate::room::occluder_drag::geometry_data(
            ecs.get::<Occluder>(entity).unwrap().source,
        )
        .unwrap(),
        PREFAB_EDITOR_GRID_SIZE,
    )
    .last()
    .unwrap()
    .rect;
    let mouse_world = vec2(handle.x + handle.w * 0.5, handle.y + handle.h * 0.5);

    assert!(editor.try_begin_active_bounds_drag(&ecs, mouse_world));
    assert!(editor.drag_state.occluder_drag.dragging);
    assert!(!editor.drag_state.dragging);
}

#[test]
fn prefab_occluder_nudge_moves_geometry_offset() {
    let mut editor = PrefabEditor::new(
        PrefabId(1),
        "Prefab".to_string(),
        StagedPrefabState::Empty,
        PrefabRoomSyncState {
            staged_prefab: StagedPrefabState::Empty,
            linked_instance_snapshots: Vec::new(),
        },
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform::default())
        .with(Occluder {
            source: OccluderSource::Geometry {
                shape: Shape2D::Aabb {
                    width: 16.0,
                    height: 16.0,
                },
                offset: Vec2::ZERO,
            },
            ..Default::default()
        })
        .finish();
    editor.set_selected_entity(Some(entity));
    clear_occluder_edit(entity);
    assert!(toggle_occluder_edit(entity));

    assert!(editor.try_nudge_active_bounds(&mut ecs, vec2(1.0, -2.0)).is_some());
    let OccluderSource::Geometry { offset, .. } = ecs.get::<Occluder>(entity).unwrap().source else {
        panic!("geometry source should remain selected");
    };
    assert_eq!(offset, vec2(1.0, -2.0));
}

#[test]
fn prefab_collider_nudge_in_frame_edit_mode_changes_only_selected_frame() {
    use crate::gui::inspector::animation_module::frame_edit;
    use engine_core::animation::{ClipDef, ClipId};
    use engine_core::ecs::{Animation, ColliderFrameKey};
    use std::collections::HashMap;

    let mut editor = PrefabEditor::new(
        PrefabId(1),
        "Prefab".to_string(),
        StagedPrefabState::Empty,
        PrefabRoomSyncState {
            staged_prefab: StagedPrefabState::Empty,
            linked_instance_snapshots: Vec::new(),
        },
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform::default())
        .with(Collider::default())
        .with(Animation {
            current: Some(ClipId::Run),
            clips: HashMap::from([(
                ClipId::Run,
                ClipDef {
                    cols: 2,
                    rows: 1,
                    ..Default::default()
                },
            )]),
            ..Default::default()
        })
        .finish();
    editor.set_selected_entity(Some(entity));
    clear_collider_edit(entity);
    assert!(toggle_collider_edit(entity));
    let animation = ecs.get::<Animation>(entity).unwrap().clone();
    frame_edit::enter(entity, &animation);
    frame_edit::step_selected_frame(entity, &animation, 1);

    let command = editor.try_nudge_active_bounds(&mut ecs, Vec2::new(2.0, 0.0));

    assert!(command.is_some());
    let collider = ecs.get::<Collider>(entity).unwrap();
    assert_eq!(collider.static_data().offset, Vec2::ZERO);
    assert_eq!(
        collider
            .effective_data_for_frame(&ClipId::Run, ColliderFrameKey { row: 0, col: 1 })
            .offset,
        Vec2::new(2.0, 0.0),
    );
    assert_eq!(
        collider
            .effective_data_for_frame(&ClipId::Run, ColliderFrameKey { row: 0, col: 0 })
            .offset,
        Vec2::ZERO,
    );

    frame_edit::exit(entity);
}

#[test]
fn prefab_interactable_handle_click_outside_hitbox_starts_handle_drag() {
    let mut editor = PrefabEditor::new(
        PrefabId(1),
        "Prefab".to_string(),
        StagedPrefabState::Empty,
        PrefabRoomSyncState {
            staged_prefab: StagedPrefabState::Empty,
            linked_instance_snapshots: Vec::new(),
        },
    );
    let mut ecs = Ecs::default();
    let entity = ecs
        .create_entity()
        .with(Transform::default())
        .with(Interactable::circle(Vec2::ZERO, 40.0))
        .finish();
    editor.set_selected_entity(Some(entity));
    clear_interactable_edit(entity);
    assert!(toggle_interactable_edit(entity));

    let interactable = ecs.get::<Interactable>(entity).unwrap();
    let handle = crate::gui::inspector::interactable_module::edit::compute_handles(
        Vec2::ZERO,
        interactable,
        PREFAB_EDITOR_GRID_SIZE,
    )
    .iter()
    .find(|handle| handle.action == crate::room::bounds_edit::HandleAction::ResizeCircleRadius)
    .unwrap()
    .rect;
    let mouse_world = vec2(handle.x + handle.w * 0.5, handle.y + handle.h * 0.5);

    assert!(editor.try_begin_active_bounds_drag(&ecs, mouse_world));
    assert!(editor.drag_state.interactable_drag.dragging);
    assert!(!editor.drag_state.dragging);
}

#[test]
fn prefab_root_keyboard_move_is_ignored() {
    let _lock = game_fs_test_lock()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let test_game = TestGameFolder::new("prefab_root_keyboard_move_ignored");
    let (editor, _, _, _) = make_prefab_session_editor(&test_game);
    let _guard = EditorServicesGuard::install(editor);

    let root_before = with_editor(|editor| {
        let root = editor.prefab_editor.as_ref().unwrap().root_entity.unwrap();
        let pos = editor
            .prefab_stage
            .as_ref()
            .unwrap()
            .ecs
            .get::<Transform>(root)
            .expect("prefab root should have transform")
            .position;
        (root, pos)
    });

    with_editor(|editor| {
        let root = editor.prefab_editor.as_ref().unwrap().root_entity.unwrap();
        let stage = editor.prefab_stage.as_mut().unwrap();
        let prefab_editor = editor.prefab_editor.as_mut().unwrap();
        prefab_editor.set_selected_entity(Some(root));
        prefab_editor.move_selected_entities_by(&mut stage.ecs, Vec2::new(1.0, 0.0));
    });
    apply_pending_commands();

    with_editor(|editor| {
        let stage = editor.prefab_stage.as_ref().unwrap();
        assert_eq!(
            stage
                .ecs
                .get::<Transform>(root_before.0)
                .map(|transform| transform.position),
            Some(root_before.1)
        );
    });
    with_command_manager(|manager| {
        assert_eq!(manager.undo_stack_len(), 0);
        assert_eq!(manager.redo_stack_len(), 0);
        assert_eq!(manager.pending_len(), 0);
    });
}
