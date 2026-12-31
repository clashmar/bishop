mod actions;
mod audio;
pub(crate) mod control;
mod modals;
mod persistence;
mod queries;
pub mod sub_editor;

pub use control::camera_controller::EditorCameraController;
pub use sub_editor::SubEditor;

use crate::animation_controller::AnimationControllerEditor;
use crate::app::audio::default_audio_manager;
use crate::app::control::escape;
use crate::canvas::grid_shader::GridRenderer;
use crate::editor_global::{push_throbbing_toast, push_toast};
use crate::game::game_editor::GameEditor;
use crate::game::GameEditorSubmode;
use crate::gui::menu_bar::MenuBar;
use crate::gui::modals::{Modal, ModalHandler, ModalRegistry};
use crate::gui::modals::delete_prefab::DeletePrefabModal;
use crate::gui::modals::prefab_picker::PrefabPickerModal;
use crate::menu::MenuEditor;
use crate::playtest::playtest_process::PlaytestProcess;
use crate::playtest::room_playtest::*;
use crate::prefab::prefab_editor::{PrefabEditor, PrefabStage};
use crate::prefab::PrefabSessionState;
use crate::room::room_editor::{self, RoomEditor};
use crate::storage::game_io::{create_new_game, load_game_by_name, startup_game_name};
use crate::storage::lua_stub_gen::refresh_event_tags_lua;
use crate::storage::export_dispatch::PendingExport;
use crate::storage::web_preview::LocalPreview;
use crate::with_panel_manager;
use crate::world::world_editor::WorldEditor;
use bishop::prelude::*;
use engine_core::animation::controller::AnimationControllerId;
use engine_core::audio::{AudioManager};
use engine_core::controls::{Controls};
use engine_core::ecs::*;
use engine_core::game::{Game};
use engine_core::logging::{omni_error, omni_info};
use engine_core::physics::collider_system;
use engine_core::rendering::{RenderSystem};
use engine_core::task::BackgroundService;
use engine_core::ui::{Toast};
use ::widgets::*;
use engine_core::worlds::*;
use engine_core::storage::editor_config;
use engine_core::task::BackgroundTask;
use std::io;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorMode {
    Game(GameEditorSubmode),
    World(WorldId),
    Room(RoomId),
    Prefab(PrefabId),
    AnimationController(AnimationControllerId),
    Menu,
}

pub struct Editor {
    pub game: Game,
    pub mode: EditorMode,
    pub return_mode: Option<EditorMode>,
    pub game_editor: GameEditor,
    pub world_editor: WorldEditor,
    pub room_editor: RoomEditor,
    pub prefab_editor: Option<PrefabEditor>,
    pub prefab_stage: Option<PrefabStage>,
    pub(crate) animation_controller_editor: AnimationControllerEditor,
    pub menu_editor: MenuEditor,
    pub camera: Camera2D,
    pub cur_world_id: Option<WorldId>,
    pub cur_room_id: Option<RoomId>,
    pub render_system: RenderSystem,
    pub menu_bar: MenuBar,
    pub modal: Modal,
    pub modal_handlers: ModalRegistry,
    pub pending_export: Option<PendingExport>,
    pub(crate) last_web_export: Option<PathBuf>,
    pub(crate) web_preview: Option<LocalPreview>,
    pub(crate) prefab_state: PrefabSessionState,
    pub(crate) pending_camera_reset: bool,
    pub toast: Option<Toast>,
    pub playtest_process: Option<PlaytestProcess>,
    pub pending_playtest_build: Option<BackgroundTask<Result<(PathBuf, PathBuf), String>>>,
    pub pending_web_export: Option<BackgroundTask<Result<PathBuf, String>>>,
    pub grid_renderer: Option<GridRenderer>,
    pub audio_manager: AudioManager,
    pub(crate) request_event_tags_refresh: bool,
    pub(crate) last_save_hash: u64,
    pub(crate) handling_close: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            game: Game::default(),
            camera: Camera2D::default(),
            mode: EditorMode::Game(GameEditorSubmode::Worlds),
            return_mode: None,
            game_editor: GameEditor::new(),
            world_editor: WorldEditor::new(),
            room_editor: RoomEditor::new(),
            prefab_editor: None,
            prefab_stage: None,
            animation_controller_editor: AnimationControllerEditor::default(),
            menu_editor: MenuEditor::new(),
            cur_world_id: None,
            cur_room_id: None,
            render_system: RenderSystem::with_default_grid_size(),
            menu_bar: MenuBar::new(),
            modal: Modal::default(),
            modal_handlers: ModalRegistry::new(),
            pending_export: None,
            last_web_export: None,
            web_preview: None,
            prefab_state: PrefabSessionState::default(),
            pending_camera_reset: false,
            toast: None,
            playtest_process: None,
            pending_playtest_build: None,
            pending_web_export: None,
            grid_renderer: None,
            audio_manager: default_audio_manager(),
            request_event_tags_refresh: false,
            last_save_hash: 0,
            handling_close: false,
        }
    }
}

impl Editor {
    pub async fn new(ctx: PlatformContext) -> io::Result<Self> {
        let mut editor = Editor::default();

        editor_config::apply_config_theme();

        let game = if let Some(name) = startup_game_name() {
            load_game_by_name(&name)?
        } else if let Some(name) = editor.prompt_new_game(ctx.clone()).await {
            create_new_game(name)
        } else {
            // User pressed Cancel
            omni_info!("User cancelled new game dialogue.");
            std::process::exit(0);
        };

        // Initialize editor icon textures using the graphics context.
        {
            let ctx_ref = ctx.borrow();
            crate::editor_assets::init_editor_icons(&*ctx_ref);
        }

        // Register all panels
        with_panel_manager(|panel_manager| {
            panel_manager.register_all_panels(&ctx.borrow());
        });

        editor.game = editor.init_game_for_editor(&ctx.borrow(), game);
        editor.load_prefab_palette_state();

        // Initialize the grid renderer
        editor.grid_renderer = Some(GridRenderer::new(&ctx.borrow()));

        editor.update_save_state_hash();
        editor.register_modal_handlers();
        editor_config::set_last_opened_game(&editor.game.name);
        Ok(editor)
    }

    pub fn update(&mut self, ctx: &mut WgpuContext) {
        self.update_handle_close_request(ctx);
        if ctx.is_close_requested() && ctx.is_exit_confirmed() {
            return;
        }

        if let Some(ref mut process) = self.playtest_process {
            if !process.poll() {
                self.playtest_process = None;
            }
        }

        self.poll_web_export(ctx);

        if let Some(ref mut build_task) = self.pending_playtest_build {
            if let Some(result) = build_task.poll() {
                self.pending_playtest_build = None;
                push_toast("Playtest ready", 2.0);
                match result {
                    Ok((exe_path, payload_path)) => {
                        if let Some(ref mut old_process) = self.playtest_process {
                            old_process.kill();
                        }
                        match PlaytestProcess::spawn(&exe_path, &payload_path) {
                            Ok(process) => {
                                self.playtest_process = Some(process);
                            }
                            Err(e) => {
                                omni_error!("Failed to launch playtest: {e}");
                            }
                        }
                    }
                    Err(e) => {
                        omni_error!("Playtest build failed: {e}");
                    }
                }
            }
        }

        let escape_pressed = Controls::escape(ctx);
        let panel_interaction_active = escape_pressed
            && with_panel_manager(|panel_manager| panel_manager.has_active_escape_interaction());
        escape::resolve_escape(escape_pressed, panel_interaction_active);
        if escape::panel_interaction_escape_requested() {
            with_panel_manager(|panel_manager| panel_manager.cancel_active_escape_interaction());
        }

        let ui_blocked = self.current_editor().should_block_canvas(ctx);

        if !self
            .active_room_editor()
            .is_some_and(|editor| editor.view_preview)
            && !ui_blocked
        {
            EditorCameraController::update(ctx, &mut self.camera);
        }

        match self.mode {
            EditorMode::Menu => {
                self.menu_editor.update(ctx, &self.camera);

                if escape::escape_available_for_editor() && !input_is_focused() {
                    self.navigate_back(ctx);
                }
            }
            EditorMode::Prefab(_) => {
                let open_prefab_picker_requested =
                    if let (Some(prefab_editor), Some(prefab_stage)) =
                        (self.prefab_editor.as_mut(), self.prefab_stage.as_mut())
                    {
                        prefab_stage.with_game_ctx_mut(|prefab_ctx| {
                            prefab_editor.update(ctx, &mut self.camera, prefab_ctx);
                        });
                        std::mem::take(&mut prefab_editor.open_prefab_picker_requested)
                    } else {
                        false
                    };
                let delete_prefab_requested = self
                    .prefab_editor
                    .as_mut()
                    .map(|prefab_editor| std::mem::take(&mut prefab_editor.delete_prefab_requested))
                    .unwrap_or(false);

                self.reconcile_active_prefab_room_preview();
                if delete_prefab_requested {
                    DeletePrefabModal.open(self, ctx);
                }
                if open_prefab_picker_requested
                    || (self.prefab_state.require_picker() && !self.modal.is_open())
                {
                    PrefabPickerModal.open(self, ctx);
                }
                if matches!(self.mode, EditorMode::Prefab(_))
                    && escape::escape_available_for_editor()
                    && !input_is_focused()
                {
                    self.navigate_back(ctx);
                }
            }
            EditorMode::AnimationController(_) => {
                let had_graph_selection = self.animation_controller_editor.has_graph_selection();
                self.animation_controller_editor
                    .update(ctx, &mut self.camera, ui_blocked);
                if escape::escape_available_for_editor()
                    && !input_is_focused()
                    && !had_graph_selection
                {
                    self.navigate_back(ctx);
                }
            }
            EditorMode::Game(GameEditorSubmode::Worlds) => {
                // Returns a world ID only when the user double-clicks a world.
                let world_entry_request = self
                    .game_editor
                    .update_worlds(ctx, &self.camera, &mut self.game)
                    .or_else(|| self.game_editor.take_requested_world_entry());
                if let Some(world_id) = world_entry_request {
                    if let Some(world) = self.game.get_world_mut(world_id) {
                        self.world_editor.init_camera(
                            ctx,
                            &mut self.camera,
                            world,
                        );
                    }
                    self.game.current_world_id = Some(world_id);
                    self.cur_world_id = Some(world_id);
                    self.mode = EditorMode::World(world_id);
                }

                if let Some(submode) = self.game_editor.take_requested_submode() {
                    self.mode = EditorMode::Game(submode);
                }
            }
            EditorMode::Game(GameEditorSubmode::Topology(world_id)) => {
                if self.game.get_world(world_id).is_none() {
                    self.mode = EditorMode::Game(GameEditorSubmode::Worlds);
                    self.pending_camera_reset = true;
                } else {
                    self.game.current_world_id = Some(world_id);
                    self.game_editor.update_topology(ctx);
                    if escape::escape_available_for_editor() && !input_is_focused() {
                        self.navigate_back(ctx);
                    }
                }
            }
            EditorMode::World(world_id) => {
                if self.pending_camera_reset {
                    self.pending_camera_reset = false;
                    if let Some(world) = self.game.get_world_mut(world_id) {
                        self.world_editor.init_camera(
                            ctx,
                            &mut self.camera,
                            world,
                        );
                    }
                }
                // Returns the id of the room that was clicked on or None
                if let Some(room_id) =
                    self.world_editor
                        .update(ctx, &mut self.camera, &mut self.game)
                {
                    self.cur_room_id = Some(room_id);
                    self.mode = EditorMode::Room(room_id);

                    // The world current room must be set
                    if let Some(world) = self.game.get_world_mut(world_id) {
                        world.current_room_id = Some(room_id);
                    }

                    // Init camera immediately, as game_editor/world_editor do on their transitions
                    if let Some(world) = self.game.get_world_mut(world_id) {
                        if let Some(room) = world.get_room(room_id) {
                            RoomEditor::init_camera(ctx, &mut self.camera, room, world.grid_size);
                        }
                    }
                }

                // Handle escape
                if escape::escape_available_for_editor() && !input_is_focused() {
                    self.navigate_back(ctx);
                }
            }
            EditorMode::Room(room_id) => {
                if self.pending_camera_reset {
                    self.pending_camera_reset = false;
                    if let Some((grid_size, room)) = self
                        .game
                        .worlds()
                        .iter()
                        .find(|w| Some(w.id) == self.game.current_world_id)
                        .and_then(|world| world.get_room(room_id).map(|r| (world.grid_size, r)))
                    {
                        RoomEditor::init_camera(ctx, &mut self.camera, room, grid_size);
                    }
                }

                let room_prefab_action;
                {
                    let active_prefab_stamp = room_editor::ActivePrefabStampState {
                        available: self.room_editor.active_prefab_id.is_some_and(|prefab_id| {
                            self.game.prefab_manager.prefabs.contains_key(&prefab_id)
                        }),
                        pivot: self
                            .room_editor
                            .active_prefab_snap_pivot(&self.game.prefab_manager),
                    };

                    let mut game_ctx = self.game.ctx_mut();
                    let current_world = game_ctx
                        .world
                        .as_deref_mut()
                        .expect("Current world id not present in game while in Room mode.");

                    self.room_editor.update(
                        ctx,
                        &mut self.camera,
                        room_editor::RoomEditorUpdateState {
                            room_id,
                            ecs: game_ctx.ecs,
                            current_world,
                            tile_registry: game_ctx.tile_registry,
                            asset_registry: game_ctx.asset_registry,
                            sprite_manager: game_ctx.sprite_manager,
                            active_prefab_stamp,
                        },
                    );
                    room_prefab_action = self.room_editor.prefab_action_request.take();

                    collider_system::update_colliders_from_sprites(
                        game_ctx.ecs,
                        game_ctx.sprite_manager,
                    );
                }

                if escape::escape_available_for_editor() && !input_is_focused() {
                    self.navigate_back(ctx);
                }

                if let Some(request) = room_prefab_action {
                    self.handle_room_prefab_action(ctx, request, room_id);
                }

                // Launch play‑test if the play button was pressed
                if self.room_editor.request_play {
                    if self.pending_playtest_build.is_none() {
                        self.save();
                        // Serialize payload synchronously (needs &self.game which isn't Send)
                        let room = self.get_room_from_id(&room_id);
                        let payload_path = match write_playtest_payload(room, &self.game) {
                            Ok(p) => p,
                            Err(e) => {
                                omni_error!("Could not write playtest payload: {e}");
                                self.room_editor.request_play = false;
                                return;
                            }
                        };

                        // In release mode, binary extraction is instant; launch synchronously
                        if !cfg!(debug_assertions) {
                            match resolve_playtest_binary() {
                                Ok(exe_path) => {
                                    if let Some(ref mut old_process) = self.playtest_process {
                                        old_process.kill();
                                    }
                                    match PlaytestProcess::spawn(&exe_path, &payload_path) {
                                        Ok(process) => {
                                            self.playtest_process = Some(process);
                                        }
                                        Err(e) => {
                                            omni_error!("Failed to launch playtest: {e}");
                                        }
                                    }
                                }
                                Err(e) => {
                                    omni_error!("{e}");
                                }
                            }
                        } else {
                            // Dev mode: cargo build runs in the background
                            push_throbbing_toast("Building playtest");
                            self.pending_playtest_build = Some(BackgroundTask::spawn(move || {
                                resolve_playtest_binary()
                                    .map(|exe_path| (exe_path, payload_path))
                                    .map_err(|e| e.to_string())
                            }));
                        }
                    }
                    self.room_editor.request_play = false;
                }
            }
        }

        self.handle_shortcuts(ctx);
        self.audio_manager.poll(ctx.get_frame_time());
    }

    pub fn draw(&mut self, ctx: &mut WgpuContext) {
        if self.pending_camera_reset {
            self.pending_camera_reset = false;
            self.game_editor
                .init_camera(ctx, &mut self.camera, &mut self.game);
        }

        match self.mode {
            EditorMode::Menu => self.menu_editor.draw(ctx, &self.camera, &mut self.game),
            EditorMode::Prefab(_) => {
                if let (Some(prefab_editor), Some(prefab_stage), Some(grid_renderer)) = (
                    self.prefab_editor.as_mut(),
                    self.prefab_stage.as_mut(),
                    &self.grid_renderer,
                ) {
                    prefab_stage.with_game_ctx_mut(|prefab_ctx| {
                        prefab_editor.draw(ctx, &self.camera, prefab_ctx, grid_renderer);
                    });
                }
            }
            EditorMode::AnimationController(_) => {
                self.animation_controller_editor
                    .draw(ctx, &mut self.camera, self.grid_renderer.as_ref());
            }
            EditorMode::Game(GameEditorSubmode::Worlds) => {
                self.game_editor.draw_worlds_view(ctx, &mut self.camera, &mut self.game);
                if let Some(submode) = self.game_editor.take_requested_submode() {
                    self.mode = EditorMode::Game(submode);
                }
            }
            EditorMode::Game(GameEditorSubmode::Topology(world_id)) => {
                if self.game.get_world(world_id).is_some() {
                    self.game.current_world_id = Some(world_id);
                    self.game_editor
                        .draw_topology_view(ctx, &mut self.camera, &mut self.game, world_id);
                }
            }
            EditorMode::World(world_id) => {
                // World id should already be set
                if self.cur_world_id.is_none() {
                    self.cur_world_id = Some(world_id);
                }

                if let Some(grid_renderer) = &self.grid_renderer {
                    self.world_editor.draw(
                        ctx,
                        world_id,
                        &self.camera,
                        &mut self.game,
                        grid_renderer,
                    );
                    if let Some(pos) = self.world_editor.pending_camera_focus.take() {
                        self.world_editor.center_on_position(&mut self.camera, pos);
                    }
                }
            }
            EditorMode::Room(room_id) => {
                // Room id should already be set
                if self.cur_room_id.is_none() {
                    self.cur_room_id = Some(room_id);
                }

                if let Some(grid_renderer) = &self.grid_renderer {
                    self.room_editor.draw(
                        ctx,
                        &self.camera,
                        room_id,
                        &mut self.game,
                        &mut self.render_system,
                        grid_renderer,
                    );

                    if self.room_editor.request_event_tags_refresh {
                        self.request_event_tags_refresh = true;
                        self.room_editor.request_event_tags_refresh = false;
                    }
                }
            }
        }

        if self.request_event_tags_refresh {
            if let Err(error) = refresh_event_tags_lua(&self.game) {
                omni_error!("Could not refresh event_tags.lua: {error}");
            }
            self.request_event_tags_refresh = false;
        }

        // Draw global UI here
        self.draw_ui(ctx);
    }

    fn draw_ui(&mut self, ctx: &mut WgpuContext) {
        if !(self
            .active_room_editor()
            .is_some_and(|editor| editor.view_preview)
            || matches!(self.mode, EditorMode::Menu) && self.menu_editor.view_preview)
        {
            crate::gui::inspector::animation_module::controller_selector::open_requested_prompt(
                self,
                ctx,
            );
            ctx.set_default_camera();

            if matches!(self.mode, EditorMode::AnimationController(_)) {
                self.animation_controller_editor
                    .draw_workspace_chrome(ctx, &mut self.game);
            }

            // Draw all panels
            with_panel_manager(|panel_manager| {
                panel_manager.update_and_draw(ctx, self.mode, self);
            });

            // Global menu options
            self.draw_menu_bar(ctx);

            // Draws and handles result of modal
            if self.handle_modal(ctx).is_some() {
                self.modal.close();
            }

            self.draw_toast(ctx);
        }
    }

    fn current_editor(&self) -> &dyn SubEditor {
        match self.mode {
            EditorMode::Menu => &self.menu_editor,
            EditorMode::Prefab(_) => self
                .prefab_editor
                .as_ref()
                .map(|editor| editor as &dyn SubEditor)
                .unwrap_or(&self.room_editor),
            EditorMode::Game(_) => &self.game_editor,
            EditorMode::World(_) => &self.world_editor,
            EditorMode::Room(_) => &self.room_editor,
            EditorMode::AnimationController(_) => &self.animation_controller_editor,
        }
    }

    pub fn current_mode(&self) -> EditorMode {
        self.mode
    }

    pub fn active_room_editor(&self) -> Option<&RoomEditor> {
        match self.mode {
            EditorMode::Room(_) => Some(&self.room_editor),
            _ => None,
        }
    }
}
