//! Separate authored-frame proof: fetch Demo assets, draw entirely through Bishop WebGL2.

mod area_light;
mod soft_shadows;

use std::cell::RefCell;
use std::collections::BTreeMap;

use bishop::camera::{Camera, Camera2D};
use bishop::draw::{Draw, DrawTextureParams};
use bishop::material::lighting_profile::{run_lighting_profile, LightingProfileMeasurement};
use bishop::material::{AmbientPassParams, LightPassGeometry, LightPassParams, LightVisibilityParams, RenderOps};
use bishop::text::{Text, TextParams};
use bishop::texture::TextureLoader;
use bishop::types::{Color, Rect, Vec2};
use bishop::web::{WebContext, WebRenderTarget};
use serde::Deserialize;

use crate::browser_fetch;
use web_shell::{DEMO_RENDERER_SHEET_PATH, demo_renderer_atlas_path};

#[derive(Deserialize)]
struct Atlas {
    frames: BTreeMap<String, FrameEntry>,
}

#[derive(Deserialize)]
struct FrameEntry {
    frame: FrameRect,
}

#[derive(Clone, Copy, Deserialize)]
struct FrameRect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

type LoadedAssets = Result<(Vec<u8>, Vec<u8>), String>;

fn initial_visibility(context: &mut WebContext, width: u32, height: u32) -> WebRenderTarget {
    let target = context.create_drawable_render_target(width, height);
    context.begin_render_to_target(&target);
    context.clear_background(Color::new(0.0, 0.0, 0.0, 1.0));
    context.end_render_to_target();
    target
}

#[derive(Default)]
struct ProofState {
    pending: Option<LoadedAssets>,
    context: Option<WebContext>,
}

thread_local! {
    static PROOF: RefCell<ProofState> = RefCell::new(ProofState::default());
}

pub(crate) fn start() {
    browser_fetch::fetch(DEMO_RENDERER_SHEET_PATH, |png| match png {
        Err(error) => set_pending(Err(error)),
        Ok(png) => {
            let atlas_url = demo_renderer_atlas_path();
            browser_fetch::fetch(&atlas_url, move |atlas| {
                set_pending(atlas.map(|atlas| (png, atlas)));
            });
        }
    });
}

fn set_pending(result: LoadedAssets) {
    PROOF.with(|state| state.borrow_mut().pending = Some(result));
}

/// Called by the Emscripten browser loop, not by an HTML/Canvas renderer.
pub(crate) fn frame(_now_ms: f64) {
    let loaded = PROOF.with(|state| {
        let mut state = state.borrow_mut();
        if state.context.is_some() {
            None
        } else {
            state.pending.take()
        }
    });
    let Some(loaded) = loaded else { return };
    match loaded.and_then(|(png, atlas)| draw_authored_frame(&png, &atlas)) {
        Ok((context, frame, text_width, profiles)) => {
            PROOF.with(|state| state.borrow_mut().context = Some(context));
            println!("BISHOP_WEBGL_RENDER_OK frame={}x{} text={text_width}", frame.w, frame.h);
            for measurement in profiles {
                print_profile_measurement(measurement);
            }
        }
        Err(error) => eprintln!("BISHOP_WEBGL_RENDER_ERROR {error}"),
    }
}

fn draw_authored_frame(
    png: &[u8],
    atlas_bytes: &[u8],
) -> Result<(WebContext, FrameRect, f32, Vec<LightingProfileMeasurement>), String> {
    let atlas: Atlas = serde_json::from_slice(atlas_bytes).map_err(|error| error.to_string())?;
    let (frame_name, entry) = atlas.frames.into_iter().next()
        .ok_or_else(|| "Demo Idle atlas contains no frames".to_owned())?;
    let frame = entry.frame;
    let mut context = WebContext::new("#bishop-canvas")?;
    let sheet = context.load_texture_from_bytes(png)?;
    if frame.w == 0 || frame.h == 0
        || !frame.x.checked_add(frame.w).is_some_and(|right| right as f32 <= sheet.width())
        || !frame.y.checked_add(frame.h).is_some_and(|bottom| bottom as f32 <= sheet.height())
    {
        return Err(format!("Demo atlas frame {frame_name:?} is outside its decoded PNG"));
    }

    context.begin_frame()?;
    let target = context.create_drawable_render_target(120, 90);
    context.begin_render_to_target(&target);
    context.clear_background(Color::rgb(0.07, 0.10, 0.17));
    let source = Rect::new(frame.x as f32, frame.y as f32, frame.w as f32, frame.h as f32);
    let size = Vec2::new(frame.w as f32, frame.h as f32);
    context.set_default_camera();
    context.draw_texture_ex(&sheet, 14.0, 13.0, Color::WHITE, DrawTextureParams {
        source: Some(source), dest_size: Some(size), ..Default::default()
    });
    // Move the transformed copy relative to the reference through a real camera viewport.
    let camera = Camera2D {
        target: Vec2::new(50.0, 35.0),
        zoom: Vec2::new(2.0 / 100.0, 2.0 / 70.0),
        viewport: Some((10, 10, 100, 70)),
        ..Default::default()
    };
    context.set_camera(&camera);
    context.push_clip_rect(Rect::new(58.0, 18.0, 12.0, 28.0));
    context.draw_texture_ex(&sheet, 51.0, 13.0, Color::rgb(0.76, 0.98, 0.76), DrawTextureParams {
        source: Some(source), dest_size: Some(size), flip_x: true,
        rotation: 0.25, pivot: Some(size * 0.5), ..Default::default()
    });
    context.pop_clip_rect();
    context.set_default_camera();
    context.end_render_to_target();

    let occlusion_proof = render_occlusion_proof(&mut context)?;
    let profile_results = run_lighting_profile(&mut context, crate::emscripten::now_ms)?;
    context.begin_render_to_target(&target);
    context.set_default_camera();
    context.draw_render_target(&occlusion_proof, 0.0, 42.0, 120.0, 48.0);
    context.end_render_to_target();

    context.set_default_camera();
    context.clear_background(Color::BLACK);
    context.draw_render_target(&target, 0.0, 0.0, 240.0, 180.0);
    let caption = "Bishop WebGL2";
    let measured = context.measure_text(caption, 14.0);
    let drawn = context.draw_text(caption, 16.0, 130.0, 14.0, Color::WHITE);
    if measured.width <= 0.0 || (measured.width - drawn.width).abs() > 0.001 {
        return Err(format!("Demo proof text measurement disagrees with drawing: {measured:?} vs {drawn:?}"));
    }
    context.draw_text_ex("Demo Idle", 135.0, 150.0, TextParams {
        font_size: 12, font_scale_aspect: 1.15, rotation: 0.17,
        color: Color::SKYBLUE, ..Default::default()
    });
    context.end_frame()?;
    Ok((context, frame, measured.width, profile_results))
}

fn pixel_luminance(pixel: [u8; 4]) -> u16 {
    pixel[0] as u16 + pixel[1] as u16 + pixel[2] as u16
}

fn print_profile_measurement(measurement: LightingProfileMeasurement) {
    let case = measurement.case;
    println!(
        "BISHOP_LIGHT_PROFILE backend=webgl2 source={:?} width={} height={} lights={} occluders={} softness_px={} median_cpu_submit_ms={:.3}",
        case.source_kind,
        case.target_width,
        case.target_height,
        case.light_count,
        case.occluder_count,
        case.shadow_softness_pixels,
        measurement.median_cpu_submit_ms,
    );
}

fn render_occlusion_proof(context: &mut WebContext) -> Result<WebRenderTarget, String> {
    let albedo = context.create_drawable_render_target(120, 32);
    let coverage = context.create_drawable_render_target(120, 32);
    let visibility = context.create_drawable_render_target(120, 32);
    let illumination_a = context.create_drawable_render_target(120, 32);
    let unshadowed_illumination = context.create_drawable_render_target(120, 32);
    let shadowed_illumination = context.create_drawable_render_target(120, 32);
    let unshadowed_output = context.create_drawable_render_target(120, 32);
    let shadowed_output = context.create_drawable_render_target(120, 32);
    let proof = context.create_drawable_render_target(120, 48);

    context.begin_render_to_target(&albedo);
    context.clear_background(Color::rgb(0.18, 0.18, 0.18));
    context.draw_rectangle(44.0, 5.0, 8.0, 22.0, Color::rgb(0.04, 0.04, 0.04));
    context.end_render_to_target();

    context.begin_render_to_target(&coverage);
    context.clear_background(Color::TRANSPARENT);
    context.draw_rectangle(44.0, 5.0, 8.0, 22.0, Color::WHITE);
    context.end_render_to_target();

    context.apply_ambient_pass(
        &albedo,
        &illumination_a,
        AmbientPassParams {
            color: [0.0, 0.0, 0.0],
            exposure: 1.0,
            darkness: 0.0,
        },
    )?;
    let geometries = [
        LightPassGeometry::Point {
            center: [16.0, 16.0],
            radius: 100.0,
            attenuation: 1.0,
        },
        LightPassGeometry::Spot {
            origin: [16.0, 16.0],
            direction: [1.0, 0.0],
            range: 100.0,
            attenuation: 1.0,
            inner_angle_radians: 0.4,
            outer_angle_radians: 0.8,
        },
        LightPassGeometry::Spot {
            origin: [16.0, 16.0],
            direction: [1.0, 0.0],
            range: 80.0,
            attenuation: 1.0,
            inner_angle_radians: 0.35,
            outer_angle_radians: 0.70,
        },
        LightPassGeometry::Area {
            center: [16.0, 16.0],
            width: 16.0,
            height: 12.0,
            rotation_radians: 0.0,
            range: 100.0,
            attenuation: 1.0,
        },
    ];
    context.begin_render_to_target(&proof);
    context.clear_background(Color::BLACK);
    context.end_render_to_target();
    let initial_visibility = initial_visibility(context, 120, 32);
    let mut point_visibility_pixels = None;
    for (index, geometry) in geometries.into_iter().enumerate() {
        let params = LightPassParams {
            geometry,
            color: [1.0, 1.0, 1.0],
            intensity: 2.0,
            pixelated: false,
            pixel_size: 1.0,
            pixel_grid_origin: [0.0, 0.0],
            shadow_softness: 0.0,
            shadow_strength: 1.0,
        };
        context.apply_light_pass(
            &illumination_a,
            &unshadowed_illumination,
            None,
            params,
        )?;
        context.composite_lighting_pass(&albedo, &unshadowed_illumination, &unshadowed_output)?;
        context.apply_light_visibility_mask(
            &coverage,
            &initial_visibility,
            &visibility,
            LightVisibilityParams {
                geometry,
                occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
                pixel_grid_cull_padding: 0.0,
                shadow_fade_strength: 0.0,
                occlusion: 1.0,
                self_shadow_receiver: false,
            },
        )?;
        context.apply_light_pass(
            &illumination_a,
            &shadowed_illumination,
            Some(&visibility),
            params,
        )?;
        context.composite_lighting_pass(&albedo, &shadowed_illumination, &shadowed_output)?;
        if index == 0 {
            point_visibility_pixels = Some((
                context.read_render_target_pixel(&unshadowed_output, 60, 16)?,
                context.read_render_target_pixel(&shadowed_output, 60, 16)?,
            ));
        }
        context.begin_render_to_target(&proof);
        context.set_default_camera();
        context.draw_render_target(&unshadowed_output, index as f32 * 30.0, 0.0, 30.0, 16.0);
        context.draw_render_target(&shadowed_output, index as f32 * 30.0, 16.0, 30.0, 16.0);
        context.end_render_to_target();
    }

    area_light::render(context, &albedo, &illumination_a, &proof)?;
    soft_shadows::verify(context, &albedo, &coverage, &illumination_a)?;

    let beam_forward = LightPassParams {
        geometry: LightPassGeometry::Spot {
            origin: [16.0, 16.0],
            direction: [1.0, 0.0],
            range: 80.0,
            attenuation: 1.0,
            inner_angle_radians: 0.35,
            outer_angle_radians: 0.70,
        },
        color: [1.0, 1.0, 1.0],
        intensity: 4.0,
        pixelated: false,
        pixel_size: 1.0,
        pixel_grid_origin: [0.0, 0.0],
        shadow_softness: 0.0,
        shadow_strength: 1.0,
    };
    let beam_reverse = LightPassParams {
        geometry: LightPassGeometry::Spot {
            origin: [16.0, 16.0],
            direction: [-1.0, 0.0],
            range: 80.0,
            attenuation: 1.0,
            inner_angle_radians: 0.35,
            outer_angle_radians: 0.70,
        },
        ..beam_forward
    };
    let beam_illumination = context.create_drawable_render_target(120, 32);
    let beam_output = context.create_drawable_render_target(120, 32);
    let reverse_illumination = context.create_drawable_render_target(120, 32);
    let reverse_output = context.create_drawable_render_target(120, 32);
    let beam_visibility = context.create_drawable_render_target(120, 32);
    let beam_shadowed_illumination = context.create_drawable_render_target(120, 32);
    let beam_shadowed_output = context.create_drawable_render_target(120, 32);

    context.apply_light_pass(&illumination_a, &beam_illumination, None, beam_forward)?;
    context.composite_lighting_pass(&albedo, &beam_illumination, &beam_output)?;
    context.apply_light_pass(&illumination_a, &reverse_illumination, None, beam_reverse)?;
    context.composite_lighting_pass(&albedo, &reverse_illumination, &reverse_output)?;
    context.apply_light_visibility_mask(
        &coverage,
        &initial_visibility,
        &beam_visibility,
        LightVisibilityParams {
            geometry: beam_forward.geometry,
            occluder_bounds: Some(Rect::new(43.0, 4.0, 10.0, 24.0)),
            pixel_grid_cull_padding: 0.0,
            shadow_fade_strength: 0.0,
            occlusion: 1.0,
            self_shadow_receiver: false,
        },
    )?;
    context.apply_light_pass(
        &illumination_a,
        &beam_shadowed_illumination,
        Some(&beam_visibility),
        beam_forward,
    )?;
    context.composite_lighting_pass(&albedo, &beam_shadowed_illumination, &beam_shadowed_output)?;

    let opaque_background = context.read_render_target_pixel(&albedo, 70, 16)?;
    let beam_lit = context.read_render_target_pixel(&beam_output, 70, 16)?;
    let beam_outside_cone = context.read_render_target_pixel(&beam_output, 40, 0)?;
    let beam_out_of_range = context.read_render_target_pixel(&beam_output, 110, 16)?;
    let reverse_left = context.read_render_target_pixel(&reverse_output, 0, 16)?;
    let reverse_right = context.read_render_target_pixel(&reverse_output, 50, 16)?;
    let beam_shadowed = context.read_render_target_pixel(&beam_shadowed_output, 70, 16)?;
    let (point_unshadowed, point_shadowed) = point_visibility_pixels
        .ok_or_else(|| "point visibility proof did not render".to_owned())?;
    if opaque_background[3] == 0
        || pixel_luminance(beam_lit) <= pixel_luminance(opaque_background)
        || pixel_luminance(beam_lit) <= pixel_luminance(beam_outside_cone)
        || pixel_luminance(beam_lit) <= pixel_luminance(beam_out_of_range)
        || pixel_luminance(reverse_left) <= pixel_luminance(reverse_right)
        || pixel_luminance(beam_lit) <= pixel_luminance(beam_shadowed)
        || pixel_luminance(point_unshadowed) <= pixel_luminance(point_shadowed)
    {
        return Err(format!(
            "directional beam proof failed (no normals): background={opaque_background:?}, lit={beam_lit:?}, cone={beam_outside_cone:?}, range={beam_out_of_range:?}, reverse=({reverse_left:?}, {reverse_right:?}), shadow={beam_shadowed:?}, point_shadow=({point_unshadowed:?}, {point_shadowed:?})",
        ));
    }
    println!("BISHOP_WEBGL_LIGHT_PASS_OK kinds=point,spot,directional-beam,area cases=visible,occluded");
    println!("BISHOP_WEBGL_DIRECTIONAL_BEAM_OK cases=background,rotated,range,cone,occluded no_normals=true");
    Ok(proof)
}
