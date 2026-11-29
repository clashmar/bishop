use crate::BishopContext;
use crate::material::{AmbientPassParams, PointLightPassParams};
use crate::types::Color;

/// One repeatable point-light profiling case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightingProfileCase {
    /// Width of the offscreen target in pixels.
    pub target_width: u32,
    /// Height of the offscreen target in pixels.
    pub target_height: u32,
    /// Number of point-light passes in the case.
    pub light_count: usize,
    /// Number of authored rectangles in the occluder coverage.
    pub occluder_count: usize,
}

/// CPU submission time for one profiling case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightingProfileMeasurement {
    /// The profiled light and occluder counts and target dimensions.
    pub case: LightingProfileCase,
    /// Median CPU submission time in milliseconds, excluding one warmup run.
    pub median_cpu_submit_ms: f64,
}

/// Cases used to compare light and occluder scaling across render backends.
pub const LIGHTING_PROFILE_CASES: &[LightingProfileCase] = &[
    profile_case(120, 90, 1, 1),
    profile_case(120, 90, 4, 1),
    profile_case(120, 90, 8, 1),
    profile_case(120, 90, 1, 4),
    profile_case(120, 90, 4, 4),
    profile_case(120, 90, 8, 4),
    profile_case(120, 90, 1, 8),
    profile_case(120, 90, 4, 8),
    profile_case(120, 90, 8, 8),
    profile_case(240, 180, 4, 4),
];

/// Runs the same point-light profiling matrix on any Bishop graphics backend.
pub fn run_lighting_profile<C, F>(
    context: &mut C,
    mut now_ms: F,
) -> Result<Vec<LightingProfileMeasurement>, String>
where
    C: BishopContext,
    F: FnMut() -> f64,
{
    LIGHTING_PROFILE_CASES
        .iter()
        .copied()
        .map(|case| {
            profile_lighting_case(context, case, &mut now_ms).map(|median_cpu_submit_ms| {
                LightingProfileMeasurement { case, median_cpu_submit_ms }
            })
        })
        .collect()
}

const fn profile_case(
    target_width: u32,
    target_height: u32,
    light_count: usize,
    occluder_count: usize,
) -> LightingProfileCase {
    LightingProfileCase { target_width, target_height, light_count, occluder_count }
}

fn profile_lighting_case<C, F>(
    context: &mut C,
    case: LightingProfileCase,
    now_ms: &mut F,
) -> Result<f64, String>
where
    C: BishopContext,
    F: FnMut() -> f64,
{
    let albedo = context.create_drawable_render_target(case.target_width, case.target_height);
    let coverage = context.create_drawable_render_target(case.target_width, case.target_height);
    let visibility = context.create_drawable_render_target(case.target_width, case.target_height);
    let illumination_a = context.create_drawable_render_target(case.target_width, case.target_height);
    let illumination_b = context.create_drawable_render_target(case.target_width, case.target_height);
    let output = context.create_drawable_render_target(case.target_width, case.target_height);
    let mut timings = Vec::with_capacity(5);

    for iteration in 0..6 {
        let started_at = now_ms();
        context.begin_render_to_target(&albedo);
        context.clear_background(Color::rgb(0.18, 0.18, 0.18));
        for index in 0..case.occluder_count {
            let x = (index + 1) as f32 * case.target_width as f32
                / (case.occluder_count + 1) as f32;
            context.draw_rectangle(
                x - 1.0,
                4.0,
                2.0,
                case.target_height as f32 - 8.0,
                Color::rgb(0.04, 0.04, 0.04),
            );
        }
        context.end_render_to_target();

        context.begin_render_to_target(&coverage);
        context.clear_background(Color::TRANSPARENT);
        for index in 0..case.occluder_count {
            let x = (index + 1) as f32 * case.target_width as f32
                / (case.occluder_count + 1) as f32;
            context.draw_rectangle(
                x - 1.0,
                4.0,
                2.0,
                case.target_height as f32 - 8.0,
                Color::WHITE,
            );
        }
        context.end_render_to_target();

        context.apply_ambient_pass(
            &albedo,
            &illumination_a,
            AmbientPassParams { color: [0.0, 0.0, 0.0], exposure: 1.0, darkness: 0.0 },
        )?;
        let mut source_is_a = true;
        for index in 0..case.light_count {
            let x = (index + 1) as f32 * case.target_width as f32
                / (case.light_count + 1) as f32;
            let params = PointLightPassParams {
                center: [x, case.target_height as f32 * 0.5],
                color: [1.0, 0.9, 0.7],
                intensity: 1.0,
                radius: 64.0,
                attenuation: 1.0,
                pixelated: false,
                pixel_size: 1.0,
                pixel_grid_origin: [0.0, 0.0],
            };
            context.apply_point_light_visibility_mask(&coverage, &visibility, params)?;
            let (source, destination) = if source_is_a {
                (&illumination_a, &illumination_b)
            } else {
                (&illumination_b, &illumination_a)
            };
            context.apply_point_light_pass(source, destination, Some(&visibility), params)?;
            source_is_a = !source_is_a;
        }
        let illumination = if source_is_a { &illumination_a } else { &illumination_b };
        context.composite_lighting_pass(&albedo, illumination, &output)?;
        if iteration > 0 {
            timings.push(now_ms() - started_at);
        }
    }

    timings.sort_by(f64::total_cmp);
    Ok(timings[timings.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::{LIGHTING_PROFILE_CASES, LightingProfileCase};

    #[test]
    fn lighting_profile_cases_cover_increasing_light_and_occluder_counts() {
        let baseline = LIGHTING_PROFILE_CASES
            .iter()
            .filter(|case| (case.target_width, case.target_height) == (120, 90))
            .map(|case| (case.light_count, case.occluder_count))
            .collect::<Vec<_>>();

        assert_eq!(
            baseline,
            [
                (1, 1),
                (4, 1),
                (8, 1),
                (1, 4),
                (4, 4),
                (8, 4),
                (1, 8),
                (4, 8),
                (8, 8),
            ]
        );
    }

    #[test]
    fn lighting_profile_cases_include_a_larger_target() {
        assert!(LIGHTING_PROFILE_CASES.contains(&LightingProfileCase {
            target_width: 240,
            target_height: 180,
            light_count: 4,
            occluder_count: 4,
        }));
    }
}
