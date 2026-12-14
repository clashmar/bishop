use crate::animation_controller::AnimationControllerEditor;
use crate::gui::inspector::shell::Inspector;

#[test]
fn animation_controller_workspace_uses_the_shared_inspector_shell() {
    let editor = AnimationControllerEditor::default();
    let _: &Inspector = &editor.inspector;
}
