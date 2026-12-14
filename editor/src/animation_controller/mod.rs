mod actions;
mod canvas;
mod condition_editor;
mod condition_operand_editor;
mod document;
mod drag;
mod geometry;
mod interaction;
mod property_controls;
mod property_edit;
mod selection;
mod validation;
pub(crate) mod inspector;

#[cfg(test)]
mod tests;

use self::geometry::fit_camera_to_controller;
use self::interaction::GraphInteraction;
use crate::app::{Editor, EditorMode, SubEditor};
use crate::canvas::grid_shader::GridRenderer;
use crate::commands::animation_controller::graph_operations::{GraphEdit, apply_graph_edit};
use crate::commands::animation_controller::EditAnimationControllerCmd;
use crate::editor_global::{push_command, push_toast};
use crate::game::GameEditorSubmode;
use crate::gui::gui_constants::inspector as inspector_metrics;
use crate::gui::inspector::shell::Inspector;
use crate::gui::menu_bar::draw_top_panel_full;
use crate::shared::input::canvas_blocked_by_global_ui;
use crate::shared::scene_ui::inspector::InspectorContext;
use bishop::prelude::{Camera2D, Rect, Vec2, WgpuContext};
use bishop::Input;
use engine_core::animation::controller::{AnimationControllerId, ControllerNodePosition};
use engine_core::assets::AssetKey;
use engine_core::game::Game;
use engine_core::logging::omni_error;
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::ui::Toast;
use std::io::{self, ErrorKind};

pub(crate) use document::AnimationControllerDocument;

/// Owns the open controller document and the editor mode to return to.
pub(crate) struct AnimationControllerEditor {
    pub(crate) document: Option<AnimationControllerDocument>,
    pub(crate) return_mode: Option<EditorMode>,
    return_camera: Option<Camera2D>,
    active_rects: Vec<Rect>,
    interaction: GraphInteraction,
    inspector: Inspector,
    validation_issues: Vec<engine_core::animation::controller::AnimationControllerValidationIssue>,
    pending_add_state: bool,
}

impl AnimationControllerEditor {
    pub(crate) fn has_graph_selection(&self) -> bool {
        self.interaction.has_selection()
    }

    fn new() -> Self {
        Self {
            document: None,
            return_mode: None,
            return_camera: None,
            active_rects: Vec::new(),
            interaction: GraphInteraction::default(),
            inspector: Inspector::new(),
            validation_issues: Vec::new(),
            pending_add_state: false,
        }
    }

    fn enter(
        &mut self,
        document: AnimationControllerDocument,
        return_mode: EditorMode,
        return_camera: Camera2D,
    ) {
        self.document = Some(document);
        self.return_mode = Some(return_mode);
        self.return_camera = Some(return_camera);
        self.interaction.open_document();
        self.validation_issues.clear();
        self.pending_add_state = false;
    }

    fn leave(&mut self) -> Option<(EditorMode, Camera2D)> {
        self.document = None;
        self.interaction.close_document();
        self.validation_issues.clear();
        self.pending_add_state = false;
        Some((self.return_mode.take()?, self.return_camera.take()?))
    }

    pub(crate) fn update(
        &mut self,
        ctx: &mut WgpuContext,
        camera: &mut Camera2D,
        ui_blocked: bool,
    ) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        self.interaction.clear_position_preview();
        let controller_id = document.controller_id();
        let add_state_requested = std::mem::take(&mut self.pending_add_state);
        let edit = if add_state_requested {
            let controller = document.controller();
            let rightmost_x = controller
                .states
                .iter()
                .map(|state| state.position.x)
                .chain(std::iter::once(controller.any_state_position.x))
                .fold(camera.target.x, f32::max);
            Some(GraphEdit::AddState {
                position: ControllerNodePosition {
                    x: rightmost_x + 256.0,
                    y: camera.target.y,
                },
            })
        } else {
            self.interaction
                .update(ctx, camera, document.controller(), ui_blocked)
        };
        let Some(edit) = edit else {
            return;
        };
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let controller_before = document.controller().clone();
        match apply_graph_edit(&controller_before, edit) {
            Ok(result) if result.controller != controller_before => {
                self.interaction.apply_edit_result(
                    &result.edit,
                    result.created_state_id,
                    result.created_transition_id,
                );
                if add_state_requested {
                    fit_camera_to_controller(
                        camera,
                        &result.controller,
                        Vec2::new(ctx.screen_width(), ctx.screen_height()),
                    );
                }
                push_command(Box::new(EditAnimationControllerCmd::new(
                    controller_id,
                    controller_before,
                    result.controller,
                )));
            }
            Ok(_) => {}
            Err(error) => push_toast(format!("Animation controller edit failed: {error}"), 3.0),
        }
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        camera: &mut Camera2D,
        grid_renderer: Option<&GridRenderer>,
    ) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        canvas::draw(
            ctx,
            &document.controller,
            camera,
            grid_renderer,
            &self.interaction,
            &self.validation_issues,
        );
    }

    pub(crate) fn draw_workspace_chrome(&mut self, ctx: &mut WgpuContext, game: &mut Game) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        self.active_rects.clear();
        self.active_rects.push(draw_top_panel_full(ctx));
        self.inspector.set_rect(Rect::new(
            ctx.screen_width() - inspector_metrics::WIDTH,
            0.0,
            inspector_metrics::WIDTH,
            ctx.screen_height(),
        ));
        let inspector_context = InspectorContext {
            command_mode: EditorMode::AnimationController(document.controller_id()),
            show_linked_prefab_metadata: false,
            copy_selection_handled_by_host: false,
            hide_room_only_components: false,
            selected_create_parent: None,
            game_name: None,
            start_world_id: None,
            game_default_font: None,
            event_tags: Vec::new(),
            room_zone_tool_active: false,
            room_zones_visible: false,
        };
        self.inspector.select_animation_controller();
        let selected_state = self.interaction.selection().primary_state();
        let selected_transition = selected_state
            .is_none()
            .then(|| self.interaction.selection().transitions().last().copied())
            .flatten();
        let mut game_ctx = game.ctx_mut();
        let validation_issues = validation::validate_controller(
            document.controller_id(),
            document.controller(),
            game_ctx.ecs,
        );
        self.validation_issues = validation_issues.clone();
        self.inspector.animation_controller.set_context(
            document.controller_id(),
            document.controller(),
            selected_state,
            selected_transition,
            validation_issues,
        );
        self.inspector
            .draw_active_pane(ctx, &mut game_ctx, &inspector_context);
        self.pending_add_state |= self.inspector.animation_controller.take_add_state_request();
    }
}

impl SubEditor for AnimationControllerEditor {
    fn active_rects(&self) -> &[Rect] {
        &self.active_rects
    }

    fn should_block_canvas(&self, ctx: &WgpuContext) -> bool {
        let mouse_screen = ctx.mouse_position().into();
        self.active_rects
            .iter()
            .any(|rect| rect.contains(mouse_screen))
            || self.inspector.is_mouse_over(ctx)
            || canvas_blocked_by_global_ui(ctx)
    }
}

impl Default for AnimationControllerEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    /// Loads a registered controller and switches to its dedicated workspace.
    pub(crate) fn open_animation_controller(
        &mut self,
        controller_id: AnimationControllerId,
    ) -> io::Result<()> {
        let Some(record) = self
            .game
            .asset_registry
            .record(AssetKey::AnimationController(controller_id))
        else {
            let error = io::Error::new(
                ErrorKind::NotFound,
                format!("Animation controller {} is not registered", controller_id.0),
            );
            self.toast = Some(Toast::new(error.to_string(), 3.0));
            return Err(error);
        };
        let resource_path = resources_folder_current().join(&record.path);
        let document = match AnimationControllerDocument::load(controller_id, resource_path) {
            Ok(document) => document,
            Err(error) => {
                self.toast = Some(Toast::new(
                    format!("Could not open animation controller: {error}"),
                    3.0,
                ));
                return Err(error);
            }
        };

        let already_in_controller = matches!(self.mode, EditorMode::AnimationController(_));
        let (return_mode, return_camera) = if already_in_controller {
            (
                self.animation_controller_editor
                    .return_mode
                    .unwrap_or(EditorMode::Game(GameEditorSubmode::Worlds)),
                self.animation_controller_editor
                    .return_camera
                    .clone()
                    .unwrap_or_else(|| self.camera.clone()),
            )
        } else {
            (self.mode, self.camera.clone())
        };
        self.animation_controller_editor
            .enter(document, return_mode, return_camera);
        self.mode = EditorMode::AnimationController(controller_id);
        Ok(())
    }

    /// Closes the controller workspace and restores the editor mode it replaced.
    pub(crate) fn exit_animation_controller_mode(&mut self) {
        if !matches!(self.mode, EditorMode::AnimationController(_)) {
            return;
        }

        if let Some((return_mode, return_camera)) = self.animation_controller_editor.leave() {
            self.mode = return_mode;
            self.camera = return_camera;
        } else {
            self.mode = EditorMode::Game(GameEditorSubmode::Worlds);
        }
    }

    /// Saves the active animation controller document.
    pub(crate) fn save_active_animation_controller(&mut self) {
        let EditorMode::AnimationController(controller_id) = self.mode else {
            return;
        };
        let Some(document) = self.animation_controller_editor.document.as_ref() else {
            self.toast = Some(Toast::new("No animation controller is open", 3.0));
            return;
        };
        if document.controller_id() != controller_id {
            self.toast = Some(Toast::new(
                "The open animation controller does not match the active workspace",
                3.0,
            ));
            return;
        }
        match document.save() {
            Ok(()) => self.toast = Some(Toast::new("Saved", 2.5)),
            Err(error) => {
                omni_error!("Could not save animation controller: {error}");
                self.toast = Some(Toast::new(
                    format!("Could not save animation controller: {error}"),
                    3.0,
                ));
            }
        }
    }
}
