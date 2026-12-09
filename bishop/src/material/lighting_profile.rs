use crate::BishopContext;
use crate::material::{AmbientPassParams, LightPassGeometry, LightPassParams, LightVisibilityParams};
use crate::types::{Color, Rect};

/// Direct-light kind measured by the shared profiling fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LightingProfileSourceKind {
    /// Radial point source.
    Point,
    /// Cone-shaped spotlight.
    Spot,
    /// Normal-dependent directional source.
    Directional,
    /// Four-sample rectangular emitter.
    Area,
}

/// One repeatable direct-light profiling case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightingProfileCase {
    /// Direct-light source kind exercised by the case.
    pub source_kind: LightingProfileSourceKind,
    /// Width of the offscreen target in pixels.
    pub target_width: u32,
    /// Height of the offscreen target in pixels.
    pub target_height: u32,
    /// Number of direct-light passes in the case.
    pub light_count: usize,
    /// Number of authored rectangles in the occluder coverage.
    pub occluder_count: usize,
    /// Soft-shadow filter radius in destination pixels.
    pub shadow_softness_pixels: u32,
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
    profile_case(LightingProfileSourceKind::Point, 120, 90, 1, 1),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 4, 1),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 8, 1),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 1, 4),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 4, 4),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 8, 4),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 1, 8),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 4, 8),
    profile_case(LightingProfileSourceKind::Point, 120, 90, 8, 8),
    profile_case(LightingProfileSourceKind::Point, 240, 180, 4, 4),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 1, 1),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 4, 1),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 8, 1),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 1, 4),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 4, 4),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 8, 4),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 1, 8),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 4, 8),
    profile_case(LightingProfileSourceKind::Spot, 120, 90, 8, 8),
    profile_case(LightingProfileSourceKind::Spot, 240, 180, 4, 4),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 1, 1),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 4, 1),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 8, 1),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 1, 4),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 4, 4),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 8, 4),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 1, 8),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 4, 8),
    profile_case(LightingProfileSourceKind::Directional, 120, 90, 8, 8),
    profile_case(LightingProfileSourceKind::Directional, 240, 180, 4, 4),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 1, 1),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 4, 1),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 8, 1),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 1, 4),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 4, 4),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 8, 4),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 1, 8),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 4, 8),
    profile_case(LightingProfileSourceKind::Area, 120, 90, 8, 8),
    profile_case(LightingProfileSourceKind::Area, 240, 180, 4, 4),
    profile_case_with_softness(LightingProfileSourceKind::Spot, 1920, 1080, 1, 1, 48),
];

/// Runs the same direct-light profiling matrix on any Bishop graphics backend.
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
    source_kind: LightingProfileSourceKind,
    target_width: u32,
    target_height: u32,
    light_count: usize,
    occluder_count: usize,
) -> LightingProfileCase {
    LightingProfileCase {
        source_kind,
        target_width,
        target_height,
        light_count,
        occluder_count,
        shadow_softness_pixels: 0,
    }
}

const fn profile_case_with_softness(
    source_kind: LightingProfileSourceKind,
    target_width: u32,
    target_height: u32,
    light_count: usize,
    occluder_count: usize,
    shadow_softness_pixels: u32,
) -> LightingProfileCase {
    LightingProfileCase {
        source_kind,
        target_width,
        target_height,
        light_count,
        occluder_count,
        shadow_softness_pixels,
    }
}

fn profile_occluder_bounds(case: LightingProfileCase) -> Option<Rect> {
    if case.occluder_count == 0 {
        return None;
    }
    let first_x = case.target_width as f32 / (case.occluder_count + 1) as f32;
    let last_x = case.occluder_count as f32 * case.target_width as f32
        / (case.occluder_count + 1) as f32;
    Some(Rect::new(
        first_x - 2.0,
        3.0,
        last_x - first_x + 4.0,
        case.target_height as f32 - 6.0,
    ))
}

fn profile_geometry(
    source_kind: LightingProfileSourceKind,
    x: f32,
    y: f32,
    target_width: u32,
) -> LightPassGeometry {
    let range = if target_width >= 1000 {
        target_width as f32 * 0.2734
    } else {
        64.0
    };
    match source_kind {
        LightingProfileSourceKind::Point => LightPassGeometry::Point {
            center: [x, y],
            radius: range,
            attenuation: 1.0,
        },
        LightingProfileSourceKind::Spot => LightPassGeometry::Spot {
            origin: [x, y],
            direction: [1.0, 0.0],
            range,
            attenuation: 1.0,
            inner_angle_radians: 0.35,
            outer_angle_radians: 0.7,
        },
        LightingProfileSourceKind::Directional => LightPassGeometry::Spot {
            origin: [x, y],
            direction: [1.0, 0.0],
            range,
            attenuation: 1.0,
            inner_angle_radians: 0.35,
            outer_angle_radians: 0.7,
        },
        LightingProfileSourceKind::Area => LightPassGeometry::Area {
            center: [x, y],
            width: 16.0,
            height: 16.0,
            rotation_radians: 0.0,
            range,
            attenuation: 1.0,
        },
    }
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
        let initial_visibility = context.create_drawable_render_target(case.target_width, case.target_height);
        context.begin_render_to_target(&initial_visibility);
        context.set_default_camera();
        context.clear_background(Color::new(0.0, 0.0, 0.0, 1.0));
        context.draw_rectangle(
            0.0,
            0.0,
            case.target_width as f32,
            case.target_height as f32,
            Color::new(0.0, 0.0, 0.0, 1.0),
        );
        context.end_render_to_target();
        let mut source_is_a = true;
        for index in 0..case.light_count {
            let x = if case.target_width >= 1000 && case.light_count == 1 {
                case.target_width as f32 * 0.25
            } else {
                (index + 1) as f32 * case.target_width as f32
                    / (case.light_count + 1) as f32
            };
            let geometry = profile_geometry(
                case.source_kind,
                x,
                case.target_height as f32 * 0.5,
                case.target_width,
            );
            let params = LightPassParams {
                geometry,
                color: [1.0, 0.9, 0.7],
                intensity: 1.0,
                pixelated: false,
                pixel_size: 1.0,
                pixel_grid_origin: [0.0, 0.0],
                shadow_softness: case.shadow_softness_pixels as f32,
                shadow_strength: 1.0,
            };
            context.apply_light_visibility_mask(
                &coverage,
                &initial_visibility,
                &visibility,
                LightVisibilityParams {
                    geometry,
                    occluder_bounds: profile_occluder_bounds(case),
                    pixel_grid_cull_padding: 0.0,
                    shadow_fade_strength: 0.0,
                    occlusion: 1.0,
                    self_shadow_receiver: false,
                },
            )?;
            let (source, destination) = if source_is_a {
                (&illumination_a, &illumination_b)
            } else {
                (&illumination_b, &illumination_a)
            };
            context.apply_light_pass(
                source,
                destination,
                Some(&visibility),
                params,
            )?;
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
    use std::collections::BTreeSet;

    use super::{
        LIGHTING_PROFILE_CASES, LightPassGeometry, LightingProfileCase,
        LightingProfileSourceKind, profile_geometry,
    };

    #[test]
    fn lighting_profile_cases_cover_increasing_light_and_occluder_counts() {
        let baseline = LIGHTING_PROFILE_CASES
            .iter()
            .filter(|case| {
                case.source_kind == LightingProfileSourceKind::Point
                    && (case.target_width, case.target_height) == (120, 90)
            })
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
    fn lighting_profile_cases_cover_all_direct_light_sources() {
        let sources = LIGHTING_PROFILE_CASES
            .iter()
            .map(|case| case.source_kind)
            .collect::<BTreeSet<_>>();

        assert_eq!(
            sources,
            BTreeSet::from([
                LightingProfileSourceKind::Point,
                LightingProfileSourceKind::Spot,
                LightingProfileSourceKind::Directional,
                LightingProfileSourceKind::Area,
            ])
        );
        assert_eq!(LIGHTING_PROFILE_CASES.len(), 41);
    }

    #[test]
    fn lighting_profile_cases_include_a_larger_target() {
        assert!(LIGHTING_PROFILE_CASES.contains(&LightingProfileCase {
            source_kind: LightingProfileSourceKind::Point,
            target_width: 240,
            target_height: 180,
            light_count: 4,
            occluder_count: 4,
            shadow_softness_pixels: 0,
        }));
    }

    #[test]
    fn lighting_profile_cases_include_a_fullscreen_soft_spotlight() {
        assert!(LIGHTING_PROFILE_CASES.contains(&LightingProfileCase {
            source_kind: LightingProfileSourceKind::Spot,
            target_width: 1920,
            target_height: 1080,
            light_count: 1,
            occluder_count: 1,
            shadow_softness_pixels: 48,
        }));
    }

    #[test]
    fn fullscreen_soft_profile_uses_demo_scale_light_range() {
        let LightPassGeometry::Spot { range, .. } =
            profile_geometry(LightingProfileSourceKind::Spot, 480.0, 540.0, 1920)
        else {
            panic!("expected a spotlight profile geometry");
        };

        assert!((range - 524.928).abs() < 0.001);
    }
}
