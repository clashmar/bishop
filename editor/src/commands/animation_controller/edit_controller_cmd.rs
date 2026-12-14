use crate::app::EditorMode;
use crate::commands::editor_command_manager::EditorCommand;
use crate::editor_global::{push_toast, with_editor};
use crate::Editor;
use engine_core::animation::controller::{AnimationController, AnimationControllerId};
use engine_core::assets::AssetKey;
use engine_core::storage::path_utils::resources_folder_current;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMPORARY_FILE_ID: AtomicU64 = AtomicU64::new(0);

/// Applies one persisted animation-controller snapshot as an undoable edit.
#[derive(Debug)]
pub struct EditAnimationControllerCmd {
    controller_id: AnimationControllerId,
    before: AnimationController,
    after: AnimationController,
    applied: bool,
}

impl EditAnimationControllerCmd {
    /// Creates a snapshot command for one controller document.
    pub fn new(
        controller_id: AnimationControllerId,
        before: AnimationController,
        after: AnimationController,
    ) -> Self {
        Self {
            controller_id,
            before,
            after,
            applied: false,
        }
    }

    fn apply_snapshot(
        &self,
        editor: &mut Editor,
        expected: &AnimationController,
        replacement: &AnimationController,
    ) -> io::Result<()> {
        let Some(document) = editor.animation_controller_editor.document.as_mut() else {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "no animation controller document is open",
            ));
        };
        if document.controller_id() != self.controller_id {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "open animation controller does not match the command",
            ));
        }
        if document.controller() != expected {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "open animation controller changed before the command could be applied",
            ));
        }

        let key = AssetKey::AnimationController(self.controller_id);
        let Some(record) = editor.game.asset_registry.record(key) else {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "animation controller is not registered",
            ));
        };
        let resource_path = resources_folder_current().join(&record.path);
        let serialized_current = fs::read_to_string(&resource_path).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("could not read registered controller {}: {error}", resource_path.display()),
            )
        })?;
        let current: AnimationController =
            ron::from_str(&serialized_current).map_err(io::Error::other)?;
        if &current != expected {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "animation controller resource changed before the command could be applied",
            ));
        }

        let serialized_replacement = ron::to_string(replacement).map_err(io::Error::other)?;
        atomic_replace(&resource_path, serialized_replacement.as_bytes()).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("could not replace controller {}: {error}", resource_path.display()),
            )
        })?;
        document.replace_controller(self.controller_id, replacement.clone())
    }
}

impl EditorCommand for EditAnimationControllerCmd {
    fn execute(&mut self) {
        let result = with_editor(|editor| self.apply_snapshot(editor, &self.before, &self.after));
        match result {
            Ok(()) => self.applied = true,
            Err(error) => push_toast(format!("Edit animation controller failed: {error}"), 3.0),
        }
    }

    fn undo(&mut self) {
        if !self.applied {
            return;
        }
        let result = with_editor(|editor| self.apply_snapshot(editor, &self.after, &self.before));
        match result {
            Ok(()) => self.applied = false,
            Err(error) => push_toast(format!("Undo animation controller edit failed: {error}"), 3.0),
        }
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        current_mode == EditorMode::AnimationController(self.controller_id)
    }
}

pub(super) fn atomic_replace(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(ErrorKind::InvalidInput, "controller resource has no parent directory")
    })?;
    let file_name = path.file_name().ok_or_else(|| {
        io::Error::new(ErrorKind::InvalidInput, "controller resource has no filename")
    })?;

    for _ in 0..64 {
        let mut temporary_name = file_name.to_os_string();
        temporary_name.push(format!(
            ".tmp-{}-{}",
            std::process::id(),
            TEMPORARY_FILE_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let temporary_path = parent.join(temporary_name);
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        if let Err(error) = file.write_all(contents).and_then(|()| file.sync_all()) {
            drop(file);
            return Err(cleanup_temporary(&temporary_path, error));
        }
        drop(file);
        if let Err(error) = fs::rename(&temporary_path, path) {
            return Err(cleanup_temporary(&temporary_path, error));
        }
        return Ok(());
    }

    Err(io::Error::new(
        ErrorKind::AlreadyExists,
        format!("could not reserve a temporary file beside {}", path.display()),
    ))
}

fn cleanup_temporary(path: &Path, original_error: io::Error) -> io::Error {
    match fs::remove_file(path) {
        Ok(()) => original_error,
        Err(cleanup_error) => io::Error::new(
            original_error.kind(),
            format!("{original_error}; could not remove temporary file: {cleanup_error}"),
        ),
    }
}
