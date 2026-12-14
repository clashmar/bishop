use crate::app::{Editor, EditorMode};
use crate::commands::scene::context::with_scene_ctx;
use crate::editor_global::push_command;
use crate::gui::inspector::animation_module::controller_selector::{
    controller_file_name, create_controller_command,
};
use crate::gui::modals::{
    open_modal_with_prompt, take_modal_result, Modal, ModalHandler, ModalResult,
};
use crate::gui::prompts::{StringPrompt, StringPromptResult};
use bishop::prelude::WgpuContext;
use engine_core::ecs::{Animation, Entity};
use engine_core::ui::Toast;
use std::cell::RefCell;
use std::thread::LocalKey;

thread_local! {
    static CREATE_CONTROLLER_RESULT: RefCell<Option<StringPromptResult>> = const { RefCell::new(None) };
    static CREATE_CONTROLLER_TARGET: RefCell<Option<(Entity, EditorMode)>> = const { RefCell::new(None) };
}

/// Prompts for a controller filename and queues an atomic create-and-assign command.
pub(crate) struct AnimationControllerCreateModal;

crate::register_modal!(AnimationControllerCreateModal);

/// Stores the Animation component targeted by the next controller prompt.
pub(crate) fn set_target(target: (Entity, EditorMode)) {
    CREATE_CONTROLLER_TARGET.with(|active| *active.borrow_mut() = Some(target));
}

/// Takes the Animation component targeted by the active controller prompt.
pub(crate) fn take_target() -> Option<(Entity, EditorMode)> {
    CREATE_CONTROLLER_TARGET.with(|active| active.borrow_mut().take())
}

impl ModalHandler for AnimationControllerCreateModal {
    type Result = StringPromptResult;

    fn result_store(&self) -> &'static LocalKey<RefCell<Option<Self::Result>>> {
        &CREATE_CONTROLLER_RESULT
    }

    fn open(&mut self, editor: &mut Editor, ctx: &WgpuContext) {
        editor.modal = Modal::new(ctx, 400.0, 180.0);
        let mut prompt = StringPrompt::new(editor.modal.rect, "Create animation controller:")
            .with_initial_value("New Controller");
        open_modal_with_prompt(
            &mut editor.modal,
            move |ctx| prompt.draw(ctx),
            &CREATE_CONTROLLER_RESULT,
        );
    }

    fn handle(
        &mut self,
        editor: &mut Editor,
        _ctx: &mut WgpuContext,
        result: Self::Result,
    ) -> Option<ModalResult> {
        match result {
            StringPromptResult::Confirmed(name) => queue_create_and_assign(editor, &name),
            StringPromptResult::Cancelled => {
                take_target();
            }
        }
        editor.modal.close();
        None
    }

    fn on_outside_click(&mut self, _editor: &mut Editor) {
        take_target();
        take_modal_result(&CREATE_CONTROLLER_RESULT);
    }
}

fn queue_create_and_assign(editor: &mut Editor, name: &str) {
    let Some((entity, mode)) = take_target() else {
        return;
    };
    let file_name = match controller_file_name(name, &editor.game.asset_registry) {
        Ok(file_name) => file_name,
        Err(error) => {
            editor.toast = Some(Toast::new(error, 3.0));
            return;
        }
    };
    let animation = with_scene_ctx(editor, mode, |context| {
        context.ecs().get::<Animation>(entity).cloned()
    });
    let Some(animation) = animation else {
        editor.toast = Some(Toast::new(
            "The selected Animation component is no longer available",
            3.0,
        ));
        return;
    };
    match create_controller_command(file_name, entity, mode, &animation) {
        Ok(command) => push_command(Box::new(command)),
        Err(error) => editor.toast = Some(Toast::new(error.to_string(), 3.0)),
    }
}
