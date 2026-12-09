use crate::app::EditorMode;
use crate::commands::asset::register_asset_cmd::register_asset;
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::scene::context::with_scene_ctx;
use crate::commands::scene::{
    capture_component_transient_state,
    restore_component_transient_state,
    ComponentTransientState,
    UpdateComponentCmd,
};
use crate::editor_global::push_toast;
use crate::prefab::instance_sync::sync_prefab_overrides_for_entity;
use crate::with_editor;
use crate::Editor;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationState, AnimationStateId,
    ControllerNodePosition, ControllerPlayback,
};
use engine_core::animation::ClipId;
use engine_core::assets::{AssetKey, AssetKind, AssetRecord, AssetRegistry};
use engine_core::constants::extensions;
use engine_core::ecs::{Animation, Entity};
use engine_core::storage::path_utils::resources_folder_current;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

/// Undoable creation and optional assignment of an animation-controller asset.
#[derive(Debug)]
pub struct CreateAnimationControllerCmd {
    file_name: PathBuf,
    contents: String,
    registered_asset: Option<(AssetKey, AssetRecord)>,
    assignment: Option<AnimationAssignmentSnapshot>,
    active: bool,
}

#[derive(Debug)]
struct AnimationAssignmentSnapshot {
    entity: Entity,
    mode: EditorMode,
    before_ron: String,
    before_transient_state: ComponentTransientState,
    after_snapshot: Option<AnimationAssignmentAfterSnapshot>,
}

#[derive(Clone, Debug)]
struct AnimationAssignmentAfterSnapshot {
    ron: String,
    transient_state: ComponentTransientState,
}

impl CreateAnimationControllerCmd {
    /// Creates an undoable command for a new `.animator` filename.
    pub fn new(file_name: impl AsRef<Path>) -> io::Result<Self> {
        let contents = ron::to_string(&initial_controller(Vec::new())).map_err(io::Error::other)?;
        Ok(Self {
            file_name: file_name.as_ref().to_path_buf(),
            contents,
            registered_asset: None,
            assignment: None,
            active: false,
        })
    }

    /// Assigns the newly created controller to the specified Animation component.
    pub fn with_assignment(
        mut self,
        entity: Entity,
        mode: EditorMode,
        animation: Animation,
    ) -> io::Result<Self> {
        let clips = animation.clips.keys().cloned().collect();
        self.contents = ron::to_string(&initial_controller(clips)).map_err(io::Error::other)?;
        let before_ron = ron::to_string(&animation).map_err(io::Error::other)?;
        let before_transient_state =
            capture_component_transient_state(Animation::TYPE_NAME, &animation);
        self.assignment = Some(AnimationAssignmentSnapshot {
            entity,
            mode,
            before_ron,
            before_transient_state,
            after_snapshot: None,
        });
        Ok(self)
    }

    fn perform(&mut self, editor: &mut Editor) -> io::Result<()> {
        if let Some(assignment) = &self.assignment {
            let has_animation = with_scene_ctx(editor, assignment.mode, |context| {
                context.ecs().get::<Animation>(assignment.entity).is_some()
            });
            if !has_animation {
                return Err(io::Error::new(
                    ErrorKind::NotFound,
                    "target Animation component is unavailable",
                ));
            }
        }

        let relative_path = self.resource_relative_path()?;
        let (key, record) = if let Some((key, record)) = &self.registered_asset {
            let full_path = resources_folder_current().join(&record.path);
            create_file_exclusively(&full_path, self.contents.as_bytes())?;
            if let Err(error) = editor.game.asset_registry.insert(*key, record.clone()) {
                return Err(error_after_file_cleanup(&full_path, error));
            }
            (*key, record.clone())
        } else {
            self.create_and_register(editor, &relative_path)?
        };

        let AssetKey::AnimationController(controller_id) = key else {
            let error = io::Error::new(
                ErrorKind::InvalidData,
                "controller registration produced a non-controller asset key",
            );
            return Err(error_after_asset_rollback(
                editor,
                key,
                &record,
                &resources_folder_current().join(&record.path),
                error,
            ));
        };

        if let Some(assignment) = &mut self.assignment {
            let after_snapshot = match &assignment.after_snapshot {
                Some(snapshot) => snapshot.clone(),
                None => match assignment.prepare_after_snapshot(controller_id) {
                    Ok(snapshot) => {
                        assignment.after_snapshot = Some(snapshot.clone());
                        snapshot
                    }
                    Err(error) => {
                        return Err(error_after_asset_rollback(
                            editor,
                            key,
                            &record,
                            &resources_folder_current().join(&record.path),
                            error,
                        ));
                    }
                },
            };
            apply_animation_snapshot(
                editor,
                assignment.entity,
                assignment.mode,
                after_snapshot.ron,
                &after_snapshot.transient_state,
            );
        }

        self.registered_asset = Some((key, record));
        self.active = true;
        editor.save();
        Ok(())
    }

    fn create_and_register(
        &self,
        editor: &mut Editor,
        relative_path: &Path,
    ) -> io::Result<(AssetKey, AssetRecord)> {
        let full_path = resources_folder_current().join(relative_path);
        create_file_exclusively(&full_path, self.contents.as_bytes())?;

        let registration = register_asset(editor, AssetKind::AnimationController, &full_path);
        let (key, newly_registered) = match registration {
            Ok(registration) => registration,
            Err(error) => return Err(error_after_file_cleanup(&full_path, error)),
        };
        if !newly_registered {
            let error = io::Error::new(
                ErrorKind::AlreadyExists,
                "controller path is already registered",
            );
            return Err(error_after_file_cleanup(&full_path, error));
        }
        let Some(record) = editor.game.asset_registry.record(key).cloned() else {
            let error = io::Error::new(
                ErrorKind::InvalidData,
                "controller registration did not create an asset record",
            );
            return Err(error_after_file_cleanup(&full_path, error));
        };
        Ok((key, record))
    }

    fn resource_relative_path(&self) -> io::Result<PathBuf> {
        if self.file_name.as_os_str().is_empty()
            || self.file_name.is_absolute()
            || self
                .file_name
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "controller filename must be a non-empty relative path",
            ));
        }
        if self
            .file_name
            .extension()
            .and_then(|extension| extension.to_str())
            != Some(extensions::ANIMATOR)
        {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!("controller filename must use .{}", extensions::ANIMATOR),
            ));
        }

        Ok(AssetRegistry::asset_folder(AssetKind::AnimationController).join(&self.file_name))
    }
}

impl AnimationAssignmentSnapshot {
    fn prepare_after_snapshot(
        &self,
        controller_id: AnimationControllerId,
    ) -> io::Result<AnimationAssignmentAfterSnapshot> {
        let mut animation: Animation =
            ron::from_str(&self.before_ron).map_err(io::Error::other)?;
        restore_component_transient_state(
            Animation::TYPE_NAME,
            &mut animation,
            &self.before_transient_state,
        );
        animation.controller = Some(controller_id);
        animation.controller_runtime = None;
        animation.controller_override = false;
        animation.controller_diagnostic = None;

        Ok(AnimationAssignmentAfterSnapshot {
            ron: ron::to_string(&animation).map_err(io::Error::other)?,
            transient_state: capture_component_transient_state(Animation::TYPE_NAME, &animation),
        })
    }
}

impl EditorCommand for CreateAnimationControllerCmd {
    fn execute(&mut self) {
        let result = with_editor(|editor| self.perform(editor));
        if let Err(error) = result {
            push_toast(format!("Create animation controller failed: {error}"), 3.0);
        }
    }

    fn undo(&mut self) {
        if !self.active {
            return;
        }

        let result = with_editor(|editor| self.undo_in_editor(editor));
        if let Err(error) = result {
            push_toast(format!("Undo create animation controller failed: {error}"), 3.0);
        }
    }

    fn applies_in_mode(&self, current_mode: EditorMode) -> bool {
        self.assignment
            .as_ref()
            .is_none_or(|assignment| assignment.mode == current_mode)
    }
}

impl CreateAnimationControllerCmd {
    fn undo_in_editor(&mut self, editor: &mut Editor) -> io::Result<()> {
        let Some((key, record)) = &self.registered_asset else {
            self.active = false;
            return Ok(());
        };
        if editor.game.asset_registry.record(*key) != Some(record) {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "controller registry record changed before undo",
            ));
        }

        if self
            .assignment
            .as_ref()
            .is_some_and(|assignment| assignment.after_snapshot.is_none())
        {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "active controller assignment is missing its redo snapshot",
            ));
        }

        let full_path = resources_folder_current().join(&record.path);
        if full_path.exists() && fs::read(&full_path)? != self.contents.as_bytes() {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "controller file changed before undo; preserving the external contents",
            ));
        }

        if let Some(assignment) = &self.assignment {
            apply_animation_snapshot(
                editor,
                assignment.entity,
                assignment.mode,
                assignment.before_ron.clone(),
                &assignment.before_transient_state,
            );
        }

        let removed_record = editor.game.asset_registry.remove_record(*key);
        if removed_record.as_ref() != Some(record) {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "controller registry record could not be removed",
            ));
        }
        if full_path.exists() {
            if let Err(error) = fs::remove_file(&full_path) {
                let registry_restore_error = editor
                    .game
                    .asset_registry
                    .insert(*key, record.clone())
                    .err();
                if let Some(assignment) = &self.assignment {
                    if let Some(after_snapshot) = &assignment.after_snapshot {
                        apply_animation_snapshot(
                            editor,
                            assignment.entity,
                            assignment.mode,
                            after_snapshot.ron.clone(),
                            &after_snapshot.transient_state,
                        );
                    }
                }
                return match registry_restore_error {
                    Some(restore_error) => Err(io::Error::new(
                        error.kind(),
                        format!("{error}; failed to restore controller registry record: {restore_error}"),
                    )),
                    None => Err(error),
                };
            }
        }

        self.active = false;
        editor.save();
        Ok(())
    }
}

fn apply_animation_snapshot(
    editor: &mut Editor,
    entity: Entity,
    mode: EditorMode,
    ron: String,
    transient_state: &ComponentTransientState,
) {
    UpdateComponentCmd::apply(entity, mode, Animation::TYPE_NAME, ron, transient_state, editor);
    if matches!(mode, EditorMode::Room(_)) {
        sync_prefab_overrides_for_entity(
            &mut editor.game.ecs,
            &editor.game.prefab_manager,
            entity,
        );
    }
}

fn create_file_exclusively(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                format!("'{}' already exists", path.display()),
            ));
        }
        Err(error) => return Err(error),
    };
    if let Err(error) = file.write_all(contents) {
        drop(file);
        return Err(error_after_file_cleanup(path, error));
    }
    Ok(())
}

fn error_after_file_cleanup(path: &Path, error: io::Error) -> io::Error {
    match remove_created_file(path) {
        Ok(()) => error,
        Err(cleanup_error) => io::Error::new(
            error.kind(),
            format!("{error}; failed to remove the newly created file: {cleanup_error}"),
        ),
    }
}

fn remove_created_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn error_after_asset_rollback(
    editor: &mut Editor,
    key: AssetKey,
    record: &AssetRecord,
    path: &Path,
    error: io::Error,
) -> io::Error {
    match rollback_asset(editor, key, record, path) {
        Ok(()) => error,
        Err(rollback_error) => io::Error::new(
            error.kind(),
            format!("{error}; failed to roll back controller registration: {rollback_error}"),
        ),
    }
}

fn rollback_asset(
    editor: &mut Editor,
    key: AssetKey,
    record: &AssetRecord,
    path: &Path,
) -> io::Result<()> {
    let record_matches = editor.game.asset_registry.record(key) == Some(record);
    remove_created_file(path)?;
    if record_matches {
        let removed_record = editor.game.asset_registry.remove_record(key);
        if removed_record.as_ref() != Some(record) {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "controller registry record changed during rollback",
            ));
        }
        editor.save();
    }
    Ok(())
}

fn initial_controller(mut clips: Vec<ClipId>) -> AnimationController {
    if clips.is_empty() {
        clips.push(ClipId::Idle);
    }
    clips.sort_by_key(ClipId::canonical_name);

    let states = clips
        .into_iter()
        .enumerate()
        .map(|(index, clip)| AnimationState {
            id: AnimationStateId(index as u32),
            name: clip.canonical_name(),
            clip,
            playback: ControllerPlayback::Loop,
            position: ControllerNodePosition {
                x: (index % 3) as f32 * 320.0,
                y: (index / 3) as f32 * 180.0,
            },
        })
        .collect::<Vec<_>>();
    let entry_state = states
        .iter()
        .find(|state| state.clip == ClipId::Idle)
        .or_else(|| states.first())
        .map(|state| state.id)
        .unwrap_or(AnimationStateId(0));

    AnimationController {
        entry_state,
        any_state_position: ControllerNodePosition { x: -240.0, y: 0.0 },
        states,
        transitions: Vec::new(),
    }
}
