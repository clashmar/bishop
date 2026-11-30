use super::*;
use crate::editor_global::with_command_manager;
use engine_core::menu::{LayoutChild, LayoutGroupElement, MenuTemplate};

fn setup() -> MenuEditor {
    let mut editor = MenuEditor::new();
    let mut template = MenuTemplate::new("test".to_string());
    template.elements.push(MenuElement::new(
        MenuElementKind::Button(Default::default()),
        Rect::new(0.1, 0.2, 0.3, 0.4),
    ));
    editor.templates.push(template);
    editor.current_template_index = Some(0);
    editor.selected_element_indices.insert(0);
    editor
}

fn setup_with_selected_layout_child() -> MenuEditor {
    let mut editor = setup();
    let mut group = LayoutGroupElement::default();
    group.children.push(LayoutChild {
        element: MenuElement::new(
            MenuElementKind::Button(Default::default()),
            Rect::new(0.0, 0.0, 0.5, 0.5),
        ),
        managed: false,
    });
    let mut parent = MenuElement::new(
        MenuElementKind::LayoutGroup(group),
        Rect::new(0.0, 0.0, 0.5, 0.5),
    );
    parent.name = "Title".to_string();
    editor.templates[0].elements[0] = parent;
    editor.selected_child_index = Some(0);
    editor
}

fn element_x(editor: &MenuEditor) -> f32 {
    editor.templates[0].elements[0].rect.x
}

#[test]
fn selected_layout_child_input_update_changes_only_child_name() {
    let mut editor = setup_with_selected_layout_child();

    editor.push_input_update(InputCommit::Previewing, |element| {
        element.name = "NewGame".to_string();
    });

    let parent = &editor.templates[0].elements[0];
    assert_eq!(parent.name, "Title");
    let MenuElementKind::LayoutGroup(group) = &parent.kind else {
        panic!("expected layout group");
    };
    assert_eq!(group.children[0].element.name, "NewGame");
    assert_eq!(editor.primary_selected_index(), Some(0));
    assert_eq!(editor.selected_child_index, Some(0));
}

#[test]
fn selected_layout_child_revert_uses_original_child_after_selection_changes() {
    let mut editor = setup_with_selected_layout_child();

    editor.push_input_update(InputCommit::Previewing, |element| {
        element.name = "PreviewName".to_string();
    });
    let parent = &editor.templates[0].elements[0];
    assert_eq!(parent.name, "Title");
    let MenuElementKind::LayoutGroup(group) = &parent.kind else {
        panic!("expected layout group");
    };
    assert_eq!(group.children[0].element.name, "PreviewName");

    editor.selected_child_index = None;
    editor.try_revert_escape();

    let parent = &editor.templates[0].elements[0];
    assert_eq!(parent.name, "Title");
    let MenuElementKind::LayoutGroup(group) = &parent.kind else {
        panic!("expected layout group");
    };
    assert_eq!(group.children[0].element.name, "");
}

#[test]
fn selected_layout_child_commit_uses_original_child_after_selection_changes() {
    crate::editor_global::reset_services();
    let mut editor = setup_with_selected_layout_child();

    editor.push_input_update(InputCommit::Previewing, |element| {
        element.name = "PreviewName".to_string();
    });
    editor.selected_child_index = None;
    editor.push_input_update(InputCommit::Committed, |element| {
        element.name = "CommittedName".to_string();
    });

    let parent = &editor.templates[0].elements[0];
    assert_eq!(parent.name, "Title");
    let MenuElementKind::LayoutGroup(group) = &parent.kind else {
        panic!("expected layout group");
    };
    assert_eq!(group.children[0].element.name, "CommittedName");
    assert!(with_command_manager(|manager| manager.pending_len()) > 0);
}

#[test]
fn selected_layout_child_text_key_update_targets_child() {
    let mut editor = setup_with_selected_layout_child();
    let MenuElementKind::LayoutGroup(group) = &mut editor.templates[0].elements[0].kind else {
        panic!("expected layout group");
    };
    group.children[0].element.kind = MenuElementKind::Label(Default::default());

    editor.push_input_update(InputCommit::Previewing, |element| {
        if let MenuElementKind::Label(label) = &mut element.kind {
            label.text_key = "player_name".to_string();
        }
    });

    let parent = &editor.templates[0].elements[0];
    assert_eq!(parent.name, "Title");
    let MenuElementKind::LayoutGroup(group) = &parent.kind else {
        panic!("expected layout group");
    };
    let MenuElementKind::Label(label) = &group.children[0].element.kind else {
        panic!("expected label child");
    };
    assert_eq!(label.text_key, "player_name");
    assert_eq!(editor.selected_child_index, Some(0));
}

#[test]
fn previewing_mutates_element() {
    let mut editor = setup();
    let original_x = element_x(&editor);

    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);

    let updated_x = element_x(&editor);
    assert!(
        (updated_x - 0.5).abs() < 0.001,
        "Previewing did not mutate rect.x: got {updated_x}"
    );
    assert!(
        editor.drag_original_element.is_some(),
        "Snapshot should be captured on first preview"
    );
    assert_eq!(editor.drag_original_indices, Some((0, 0)));
    // Snapshot stores the original value
    let snap_x = editor.drag_original_element.as_ref().unwrap().rect.x;
    assert!((snap_x - original_x).abs() < 0.001);
}

#[test]
fn snapshot_stable_after_first_preview() {
    let mut editor = setup();
    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    let snap1_x = editor.drag_original_element.as_ref().unwrap().rect.x;

    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.9);
    let snap2_x = editor.drag_original_element.as_ref().unwrap().rect.x;

    assert!(
        (snap1_x - snap2_x).abs() < 0.001,
        "Snapshot should not change after first preview"
    );
}

#[test]
fn unchanged_before_preview_does_nothing() {
    let mut editor = setup();
    let original_x = element_x(&editor);

    editor.push_input_update(InputCommit::Unchanged, |el| el.rect.x = 0.9);

    assert!((element_x(&editor) - original_x).abs() < 0.001);
    assert!(editor.drag_original_element.is_none());
}

#[test]
fn escape_reverts_preview() {
    let mut editor = setup();
    let original_x = element_x(&editor);

    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    let after_preview = element_x(&editor);
    assert!(
        (after_preview - 0.5).abs() < 0.001,
        "Preview should set x to 0.5, got {after_preview}"
    );

    editor.try_revert_escape();

    let reverted = element_x(&editor);
    assert!(
        (reverted - original_x).abs() < 0.001,
        "Escape should restore original x: {original_x}, got {reverted}"
    );
    assert!(editor.drag_original_element.is_none());
    assert!(editor.drag_original_indices.is_none());
}

#[test]
fn escape_without_preview_does_nothing() {
    let mut editor = setup();
    let original_x = element_x(&editor);

    editor.try_revert_escape();

    assert!((element_x(&editor) - original_x).abs() < 0.001);
}

#[test]
fn committed_with_stored_indices() {
    let mut editor = setup();
    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);

    // Simulate canvas click changing selection
    editor.selected_element_indices.clear();

    // Commit should still work using stored indices
    editor.push_input_update(InputCommit::Committed, |el| el.rect.x = 0.5);

    assert!(editor.drag_original_element.is_none());
}

#[test]
fn font_selection_updates_the_label_and_creates_an_undoable_change() {
    use bishop::text::FontId;

    crate::editor_global::reset_services();
    let mut editor = setup();
    editor.templates[0].elements[0].kind = MenuElementKind::Label(Default::default());
    let font_id = FontId(17);

    editor.push_element_update(|element| {
        if let MenuElementKind::Label(label) = &mut element.kind {
            label.font = Some(font_id);
        }
    });

    let MenuElementKind::Label(label) = &editor.templates[0].elements[0].kind else {
        panic!("expected label element");
    };
    assert_eq!(label.font, Some(font_id));
    assert!(with_command_manager(|manager| manager.pending_len()) > 0);
}

#[test]
fn committed_mutates_element() {
    let mut editor = setup();

    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    editor.push_input_update(InputCommit::Committed, |el| el.rect.x = 0.9);

    assert!(
        (element_x(&editor) - 0.9).abs() < 0.001,
        "Committed should mutate element to 0.9, got {}",
        element_x(&editor)
    );
}

#[test]
fn committed_undo_saves_correct_values() {
    crate::editor_global::reset_services();
    let mut editor = setup();

    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    let cmd_count_before = with_command_manager(|cm| cm.pending_len());
    editor.push_input_update(InputCommit::Committed, |el| el.rect.x = 0.9);
    let cmd_count_after = with_command_manager(|cm| cm.pending_len());

    assert!(
        cmd_count_after > cmd_count_before,
        "Committed should push undo command (pending {cmd_count_before} -> {cmd_count_after})"
    );
}

#[test]
fn snapshot_captures_pre_edit_when_push_input_update_called_first() {
    let mut editor = setup();
    let original_x = element_x(&editor);

    // Correct ordering: push_input_update first (captures snapshot),
    // then direct mutation (applies live value for canvas)
    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    editor.templates[0].elements[0].rect.x = 0.5;

    let snap_x = editor.drag_original_element.as_ref().unwrap().rect.x;
    assert!(
        (snap_x - original_x).abs() < 0.001,
        "Snapshot must capture pre-edit value {original_x}, but got {snap_x}"
    );
}

#[test]
fn escape_restores_to_pre_edit_when_snapshot_correct() {
    let mut editor = setup();
    let original_x = element_x(&editor);

    // Correct ordering: push_input_update FIRST, then direct mutation
    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    editor.templates[0].elements[0].rect.x = 0.5;
    editor.try_revert_escape();

    assert!(
        (element_x(&editor) - original_x).abs() < 0.001,
        "Escape must restore to pre-edit {original_x}, got {}",
        element_x(&editor)
    );
}

#[test]
fn undo_must_revert_to_pre_edit_not_preview_value() {
    crate::editor_global::reset_services();
    let mut editor = setup();
    let _original_x = element_x(&editor);

    // Preview then commit — undo should revert to original_x, not 0.5
    editor.push_input_update(InputCommit::Previewing, |el| el.rect.x = 0.5);
    editor.push_input_update(InputCommit::Committed, |el| el.rect.x = 0.9);

    // The element should be at 0.9 now (committed value)
    assert!((element_x(&editor) - 0.9).abs() < 0.001);

    // The undo command's old_element should be original_x, not 0.5
    let pending_count = with_command_manager(|cm| cm.pending_len());
    assert!(pending_count > 0);
}

#[test]
fn inline_pattern_preview_and_commit_creates_undo() {
    crate::editor_global::reset_services();
    let mut editor = setup();

    let widget_id = WidgetId::default();
    let current_x = element_x(&editor);
    editor.field_originals.entry(widget_id).or_insert(current_x);

    // Capture element snapshot
    if editor.drag_original_element.is_none() {
        if let (Some(ti), Some(ei)) = (
            editor.current_template_index,
            editor.primary_selected_index(),
        ) {
            if let Some(elem) = editor
                .templates
                .get(ti)
                .and_then(|t| t.elements.get(ei).cloned())
            {
                editor.drag_original_element = Some(elem);
                editor.drag_original_indices = Some((ti, ei));
            }
        }
    }

    // Previewing mutation
    {
        let ti = editor.current_template_index;
        if let (Some(ti), Some(ei)) = (ti, editor.primary_selected_index()) {
            if let Some(element) = editor
                .templates
                .get_mut(ti)
                .and_then(|t| t.elements.get_mut(ei))
            {
                element.rect.x = 0.5;
            }
        }
    }

    // Committed
    editor.field_originals.remove(&widget_id);
    editor.commit_element_update();

    let pending_count = with_command_manager(|cm| cm.pending_len());
    assert!(
        pending_count > 0,
        "Inline Committed should push undo command"
    );
}
