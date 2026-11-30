use bishop::prelude::*;
use bishop::BishopApp;
use engine_core::engine_global::{set_engine_mode, EngineMode};
use game_lib::engine::Engine;
use game_lib::startup::{
    runtime_icon_for_playtest_payload, PlaytestLaunchArgs, RuntimeSettings, RuntimeSettingsHandle,
    StartupController, StartupIntent,
    StartupRequest,
};
use std::cell::RefCell;
use std::env;
use std::rc::Rc;

/// Wrapper struct for running playtest via BishopApp.
struct PlaytestApp {
    payload_path: String,
    runtime_settings: RuntimeSettingsHandle,
    engine: Option<Engine>,
    startup: Option<StartupController>,
    current_startup_request: Option<StartupRequest>,
}

impl PlaytestApp {
    fn new(payload_path: String, runtime_settings: RuntimeSettingsHandle) -> Self {
        Self {
            payload_path,
            runtime_settings,
            engine: None,
            startup: None,
            current_startup_request: None,
        }
    }
}

impl BishopApp for PlaytestApp {
    async fn init(&mut self, ctx: PlatformContext) {
        set_engine_mode(EngineMode::Playtest);
        let _ = ctx;
        let request = StartupRequest::playtest(self.payload_path.clone());
        self.current_startup_request = Some(request.clone());
        self.startup = Some(StartupController::from_request(
            request,
            self.runtime_settings.clone(),
        ));
    }

    async fn frame(&mut self, ctx: PlatformContext) {
        if let Some(engine) = &mut self.engine {
            engine.frame(ctx.clone()).await;
            self.maybe_rebootstrap();
            return;
        }

        if let Some(startup) = &mut self.startup {
            if let Some(engine) = startup.frame(ctx).await {
                self.engine = Some(engine);
                self.startup = None;
            }
        }
    }
}

impl PlaytestApp {
    fn maybe_rebootstrap(&mut self) {
        let engine = match &mut self.engine {
            Some(e) => e,
            None => return,
        };

        let next_request = if engine.save_runtime.pending_quit_to_title.get() {
            engine.save_runtime.pending_quit_to_title.set(false);
            StartupRequest {
                intent: StartupIntent::QuitToTitle,
                ..StartupRequest::playtest(self.payload_path.clone())
            }
        } else if let Some(lr) = engine.save_runtime.take_pending_runtime_load_request()
        {
            self.current_startup_request
                .clone()
                .unwrap_or_else(|| StartupRequest::playtest(self.payload_path.clone()))
                .for_runtime_load(lr)
        } else {
            return;
        };

        self.current_startup_request = Some(next_request.clone());
        self.engine = None;
        self.startup = Some(StartupController::from_request(
            next_request,
            self.runtime_settings.clone(),
        ));
    }
}

fn main() -> Result<(), RunError> {
    set_engine_mode(EngineMode::Playtest);

    let args: Vec<String> = env::args().collect();
    let launch_args = match PlaytestLaunchArgs::parse(&args) {
        Ok(args) => args,
        Err(usage) => {
            eprintln!("{usage}");
            std::process::exit(1);
        }
    };

    let runtime_settings = Rc::new(RefCell::new(RuntimeSettings::default()));
    let mut config = runtime_settings.borrow().window_config("Playtest");
    if let Some(icon) = runtime_icon_for_playtest_payload(&launch_args.payload_path) {
        config = config.with_icon(icon);
    }
    // .with_size(width as u32, height as u32)
    // .with_resizable(true);

    let app = PlaytestApp::new(launch_args.payload_path, runtime_settings);
    run_backend(config, app)
}
