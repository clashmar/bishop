use std::time::Instant;

use bishop::BishopApp;
use bishop::draw::Draw;
use bishop::material::lighting_profile::run_lighting_profile;
use bishop::prelude::{Color, PlatformContext, WindowConfig, run_backend};
use bishop::text::Text;

struct LightingProfileApp {
    completed: bool,
}

impl BishopApp for LightingProfileApp {
    async fn frame(&mut self, platform: PlatformContext) {
        if self.completed {
            return;
        }
        self.completed = true;

        let mut context = platform.borrow_mut();
        let timer_origin = Instant::now();
        match run_lighting_profile(&mut *context, || {
            timer_origin.elapsed().as_secs_f64() * 1000.0
        }) {
            Ok(measurements) => {
                for measurement in measurements {
                    let case = measurement.case;
                    println!(
                        "BISHOP_LIGHT_PROFILE backend=wgpu source={:?} width={} height={} lights={} occluders={} softness_px={} median_cpu_submit_ms={:.3}",
                        case.source_kind,
                        case.target_width,
                        case.target_height,
                        case.light_count,
                        case.occluder_count,
                        case.shadow_softness_pixels,
                        measurement.median_cpu_submit_ms,
                    );
                }
            }
            Err(error) => eprintln!("BISHOP_LIGHT_PROFILE_ERROR {error}"),
        }
        context.clear_background(Color::BLACK);
        context.draw_text("Lighting profile complete", 16.0, 32.0, 18.0, Color::WHITE);
        context.set_close_requested(true);
        context.set_exit_confirmed(true);
    }
}

fn main() -> Result<(), bishop::RunError> {
    let config = WindowConfig::new("Bishop lighting profile")
        .with_size(480, 360)
        .with_resizable(false);
    run_backend(config, LightingProfileApp { completed: false })
}
