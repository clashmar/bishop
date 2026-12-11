use crate::app::Editor;
use crate::commands::tilemap::DeleteTileSetCmd;
use crate::editor_global::push_command;
use crate::gui::modals::confirm;
use crate::gui::modals::{take_modal_result, Modal, ModalHandler, ModalResult};
use crate::gui::prompts::ConfirmPromptResult;
use bishop::prelude::*;
use engine_core::tiles::TileSetId;
use std::cell::RefCell;
use std::thread::LocalKey;

thread_local! {
    static DELETE_TILE_SET_RESULT: RefCell<Option<ConfirmPromptResult>> = const { RefCell::new(None) };
    static DELETE_TILE_SET_TARGET: RefCell<Option<TileSetId>> = const { RefCell::new(None) };
}

pub struct DeleteTileSetModal;

crate::register_modal!(DeleteTileSetModal);

impl DeleteTileSetModal {
    pub fn create(ctx: &WgpuContext, set_id: TileSetId, message: impl Into<String>) -> Modal {
        DELETE_TILE_SET_TARGET.with(|cell| *cell.borrow_mut() = Some(set_id));
        confirm::open_confirm_modal_with_message(ctx, &DELETE_TILE_SET_RESULT, message)
    }
}

impl ModalHandler for DeleteTileSetModal {
    type Result = ConfirmPromptResult;

    fn result_store(&self) -> &'static LocalKey<RefCell<Option<Self::Result>>> {
        &DELETE_TILE_SET_RESULT
    }

    fn open(&mut self, editor: &mut Editor, ctx: &WgpuContext) {
        let Some(set_id) = DELETE_TILE_SET_TARGET.with(|cell| *cell.borrow()) else {
            return;
        };
        if editor.game.tile_registry.get_set(set_id).is_some() {
            editor.modal = Self::create(ctx, set_id, "Delete this tile set and its placements?");
        }
    }

    fn handle(
        &mut self,
        editor: &mut Editor,
        _ctx: &mut WgpuContext,
        result: Self::Result,
    ) -> Option<ModalResult> {
        if let Some(set_id) = take_confirmed_target(result) {
            push_command(Box::new(DeleteTileSetCmd::new(set_id)));
        }
        editor.modal.close();
        None
    }

    fn on_outside_click(&mut self, _editor: &mut Editor) {
        DELETE_TILE_SET_TARGET.with(|cell| cell.borrow_mut().take());
        take_modal_result(self.result_store());
    }
}

fn take_confirmed_target(result: ConfirmPromptResult) -> Option<TileSetId> {
    let target = DELETE_TILE_SET_TARGET.with(|cell| cell.borrow_mut().take());
    matches!(result, ConfirmPromptResult::Confirmed).then_some(target).flatten()
}

#[cfg(test)]
mod tests {
    use super::{DELETE_TILE_SET_TARGET, take_confirmed_target};
    use crate::gui::prompts::ConfirmPromptResult;
    use engine_core::tiles::TileSetId;

    #[test]
    fn tile_set_delete_confirmation_cancel_discards_target_and_confirm_returns_it() {
        DELETE_TILE_SET_TARGET.with(|cell| *cell.borrow_mut() = Some(TileSetId(7)));
        assert_eq!(take_confirmed_target(ConfirmPromptResult::Cancelled), None);
        assert_eq!(DELETE_TILE_SET_TARGET.with(|cell| *cell.borrow()), None);

        DELETE_TILE_SET_TARGET.with(|cell| *cell.borrow_mut() = Some(TileSetId(9)));
        assert_eq!(
            take_confirmed_target(ConfirmPromptResult::Confirmed),
            Some(TileSetId(9)),
        );
        assert_eq!(DELETE_TILE_SET_TARGET.with(|cell| *cell.borrow()), None);
    }
}
