use std::cell::Cell;

use crate::theme::{set_theme, Theme, THEME_TEST_LOCK};
use bishop::material::{BishopRenderTarget, LightVisibilityParams};
use bishop::prelude::*;
use bishop::types::Rect;
use bishop::window::{DisplayMode, WindowMode};

/// Captured text draw call for test assertions.
pub struct DrawTextCall {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
    pub font: Option<bishop::text::FontId>,
    pub font_scale: f32,
    pub color: Color,
}

/// Shared test context implementing all bishop UI traits.
///
/// Captures draw operations and provides controllable input state
/// so widgets and UI components can be exercised in isolation.
pub struct WidgetTestContext {
    pub mouse_pos: (f32, f32),
    pub mouse_wheel_delta: (f32, f32),
    pub left_pressed: bool,
    pub left_down: bool,
    pub left_released: bool,
    pub right_pressed: bool,
    pub right_down: bool,
    pub right_released: bool,
    pub chars: Vec<char>,
    pub keys_down: Vec<KeyCode>,
    pub keys_pressed: Vec<KeyCode>,
    pub keys_released: Vec<KeyCode>,
    pub screen_width: f32,
    pub screen_height: f32,
    pub text_dims: Option<TextDimensions>,
    time: f64,
    pub rectangle_fills: Vec<Color>,
    pub rectangle_lines: Vec<Color>,
    pub text_colors: Vec<Color>,
    pub rect_calls: Vec<Rect>,
    pub draw_text_calls: Vec<DrawTextCall>,
    pub measured_font: Cell<Option<bishop::text::FontId>>,
    pub measured_font_scale: Cell<f32>,
    pub emission_pass_params: Vec<EmissionPassParams>,
}

impl WidgetTestContext {
    pub fn new() -> Self {
        let _guard = THEME_TEST_LOCK.lock().unwrap();
        set_theme(Theme::default());
        drop(_guard);
        Self {
            mouse_pos: (0.0, 0.0),
            mouse_wheel_delta: (0.0, 0.0),
            left_pressed: false,
            left_down: false,
            left_released: false,
            right_pressed: false,
            right_down: false,
            right_released: false,
            chars: Vec::new(),
            keys_down: Vec::new(),
            keys_pressed: Vec::new(),
            keys_released: Vec::new(),
            screen_width: 800.0,
            screen_height: 600.0,
            text_dims: None,
            time: 0.0,
            rectangle_fills: Vec::new(),
            rectangle_lines: Vec::new(),
            text_colors: Vec::new(),
            rect_calls: Vec::new(),
            draw_text_calls: Vec::new(),
            measured_font: Cell::new(None),
            measured_font_scale: Cell::new(1.0),
            emission_pass_params: Vec::new(),
        }
    }

    /// Records emission parameters for backend-forwarding assertions.
    pub fn record_emission_pass_params(&mut self, params: EmissionPassParams) {
        self.emission_pass_params.push(params);
    }

    /// Sets the current time used by widget tests.
    pub fn set_time(&mut self, time: f64) {
        self.time = time;
    }
}

impl Default for WidgetTestContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Input for WidgetTestContext {
    fn is_key_down(&self, key: KeyCode) -> bool {
        self.keys_down.contains(&key)
    }

    fn is_key_pressed(&self, key: KeyCode) -> bool {
        self.keys_pressed.contains(&key)
    }

    fn is_key_released(&self, key: KeyCode) -> bool {
        self.keys_released.contains(&key)
    }

    fn any_key_pressed(&self) -> bool {
        !self.keys_pressed.is_empty()
    }

    fn pressed_keys(&self) -> Vec<KeyCode> {
        self.keys_pressed.clone()
    }

    fn is_mouse_button_down(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left_down,
            MouseButton::Right => self.right_down,
            _ => false,
        }
    }

    fn is_mouse_button_pressed(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left_pressed,
            MouseButton::Right => self.right_pressed,
            _ => false,
        }
    }

    fn is_mouse_button_released(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left_released,
            MouseButton::Right => self.right_released,
            _ => false,
        }
    }

    fn is_mouse_button_double_clicked(&self, _button: MouseButton) -> bool {
        false
    }

    fn mouse_position(&self) -> (f32, f32) {
        self.mouse_pos
    }

    fn mouse_delta_position(&self) -> (f32, f32) {
        (0.0, 0.0)
    }

    fn mouse_wheel(&self) -> (f32, f32) {
        self.mouse_wheel_delta
    }

    fn chars_pressed(&self) -> Vec<char> {
        self.chars.clone()
    }

    fn get_time(&self) -> f64 {
        self.time
    }
}

impl Draw for WidgetTestContext {
    fn draw_rectangle(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.rectangle_fills.push(color);
        self.rect_calls.push(Rect::new(x, y, w, h));
    }

    fn draw_rectangle_lines(
        &mut self,
        _x: f32,
        _y: f32,
        _w: f32,
        _h: f32,
        _thickness: f32,
        color: Color,
    ) {
        self.rectangle_lines.push(color);
    }

    fn draw_line(
        &mut self,
        _x1: f32,
        _y1: f32,
        _x2: f32,
        _y2: f32,
        _thickness: f32,
        _color: Color,
    ) {
    }

    fn draw_circle(&mut self, _x: f32, _y: f32, _radius: f32, _color: Color) {}

    fn draw_circle_lines(
        &mut self,
        _x: f32,
        _y: f32,
        _radius: f32,
        _thickness: f32,
        _color: Color,
    ) {
    }

    fn draw_triangle(&mut self, _v1: Vec2, _v2: Vec2, _v3: Vec2, _color: Color) {}

    fn clear_background(&mut self, _color: Color) {}

    fn draw_texture(&mut self, _texture: &Texture2D, _x: f32, _y: f32, _color: Color) {}

    fn draw_texture_ex(
        &mut self,
        _texture: &Texture2D,
        _x: f32,
        _y: f32,
        _color: Color,
        _params: DrawTextureParams,
    ) {
    }

    fn push_clip_rect(&mut self, _rect: Rect) {}

    fn pop_clip_rect(&mut self) {}

    fn draw_arc_lines(
        &mut self,
        _center: Vec2,
        _radius: f32,
        _start_angle: f32,
        _end_angle: f32,
        _thickness: f32,
        _color: Color,
    ) {
    }
}

impl Text for WidgetTestContext {
    fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        font_size: f32,
        color: Color,
    ) -> TextDimensions {
        self.draw_text_ex(
            text,
            x,
            y,
            TextParams {
                font_size: font_size as u16,
                color,
                ..TextParams::default()
            },
        )
    }

    fn draw_text_ex(&mut self, text: &str, x: f32, y: f32, params: TextParams) -> TextDimensions {
        self.text_colors.push(params.color);
        self.draw_text_calls.push(DrawTextCall {
            text: text.to_string(),
            x,
            y,
            font_size: params.font_size as f32,
            font: params.font,
            font_scale: params.font_scale,
            color: params.color,
        });
        self.measure_text(text, params.font_size as f32)
    }

    fn measure_text(&self, text: &str, font_size: f32) -> TextDimensions {
        if let Some(dims) = self.text_dims {
            return dims;
        }
        TextDimensions {
            width: text.len() as f32 * font_size * 0.5,
            height: font_size,
            offset_y: 0.0,
        }
    }

    fn measure_text_ex(&self, text: &str, params: &TextParams) -> TextDimensions {
        self.measured_font.set(params.font);
        self.measured_font_scale.set(params.font_scale);
        self.measure_text(text, params.font_size as f32).scaled(
            params.font_scale * params.font_scale_aspect,
            params.font_scale,
        )
    }

    fn register_font(&mut self, _id: bishop::text::FontId, _ttf_data: &[u8]) -> Result<(), String> {
        Err("WidgetTestContext does not rasterize fonts".to_owned())
    }
}

impl Camera for WidgetTestContext {
    fn set_camera(&mut self, _camera: &Camera2D) {}

    fn set_default_camera(&mut self) {}

    fn screen_to_world(&self, _camera: &Camera2D, screen_pos: Vec2) -> Vec2 {
        screen_pos
    }

    fn create_render_target(&self, _width: u32, _height: u32) -> BishopRenderTarget {
        panic!("render targets are not used in widget tests")
    }
}

impl Window for WidgetTestContext {
    fn screen_width(&self) -> f32 {
        self.screen_width
    }

    fn screen_height(&self) -> f32 {
        self.screen_height
    }

    fn set_cursor_icon(&mut self, _icon: CursorIcon) {}

    fn toggle_fullscreen(&mut self) -> bool {
        false
    }

    fn available_display_modes(&self) -> Vec<DisplayMode> {
        Vec::new()
    }

    fn set_window_mode(&mut self, mode: WindowMode, _width: u32, _height: u32) -> WindowMode {
        mode
    }

    fn is_fullscreen(&self) -> bool {
        false
    }

    fn scale_factor(&self) -> f32 {
        1.0
    }
}

impl Time for WidgetTestContext {
    fn get_frame_time(&self) -> f32 {
        1.0 / 60.0
    }

    fn get_frame_spike_ms(&self) -> f32 {
        0.0
    }

    fn update(&mut self) {}
}

impl RenderOps for WidgetTestContext {
    fn begin_render_to_target(&mut self, _rt: &BishopRenderTarget) {}

    fn end_render_to_target(&mut self) {}

    fn draw_render_target(&mut self, _rt: &BishopRenderTarget, _x: f32, _y: f32, _w: f32, _h: f32) {
    }

    fn apply_ambient_pass(
        &mut self,
        _source: &BishopRenderTarget,
        _destination: &BishopRenderTarget,
        _params: AmbientPassParams,
    ) -> Result<(), String> {
        panic!("lighting passes are not used in widget tests")
    }

    fn apply_emission_pass(
        &mut self,
        _source_mask: &BishopRenderTarget,
        _illumination: &BishopRenderTarget,
        _destination: &BishopRenderTarget,
        _params: EmissionPassParams,
    ) -> Result<(), String> {
        self.record_emission_pass_params(_params);
        Ok(())
    }

    fn apply_light_visibility_mask(
        &mut self,
        _occluders: &BishopRenderTarget,
        _previous_visibility: &BishopRenderTarget,
        _destination: &BishopRenderTarget,
        _params: LightVisibilityParams,
    ) -> Result<(), String> {
        panic!("lighting passes are not used in widget tests")
    }

    fn apply_light_pass(
        &mut self,
        _source: &BishopRenderTarget,
        _destination: &BishopRenderTarget,
        _visibility_mask: Option<&BishopRenderTarget>,
        _params: LightPassParams,
    ) -> Result<(), String> {
        panic!("lighting passes are not used in widget tests")
    }

    fn composite_lighting_pass(
        &mut self,
        _albedo: &BishopRenderTarget,
        _illumination: &BishopRenderTarget,
        _destination: &BishopRenderTarget,
    ) -> Result<(), String> {
        panic!("lighting passes are not used in widget tests")
    }

    fn render_target_error(&self, _rt: &BishopRenderTarget) -> Option<String> {
        panic!("render targets are not used in widget tests")
    }

    fn create_drawable_render_target(&self, _width: u32, _height: u32) -> BishopRenderTarget {
        panic!("render targets are not used in widget tests")
    }
}

impl TextureLoader for WidgetTestContext {
    fn load_texture_from_bytes(&self, _data: &[u8]) -> Result<Texture2D, String> {
        panic!("textures are not used in widget tests")
    }

    fn load_texture_from_path(&self, _path: &str) -> Result<Texture2D, String> {
        panic!("textures are not used in widget tests")
    }

    fn empty_texture(&self) -> Texture2D {
        panic!("textures are not used in widget tests")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bishop::material::emission_pass_targets_are_distinct;

    #[test]
    fn emission_pass_uses_distinct_source_and_destination() {
        let source_mask = 1;
        let illumination = 2;
        let destination = 3;

        assert!(emission_pass_targets_are_distinct(
            &source_mask,
            &illumination,
            &destination,
        ));
        assert!(!emission_pass_targets_are_distinct(
            &source_mask,
            &illumination,
            &source_mask,
        ));
    }

    #[cfg(feature = "wgpu")]
    #[test]
    fn emission_pass_parameters_are_forwarded() {
        let mut context = WidgetTestContext::new();
        let params = EmissionPassParams {
            color: [0.2, 0.4, 0.8],
            intensity: 3.0,
            halo_spread: 24.0,
            pixelated: true,
            pixel_size: 6.0,
            pixel_grid_origin: [11.0, 19.0],
        };

        context.record_emission_pass_params(params);

        assert_eq!(context.emission_pass_params, vec![params]);
    }

    #[cfg(not(feature = "wgpu"))]
    #[test]
    fn emission_pass_parameters_are_forwarded() {
        let mut context = WidgetTestContext::new();
        let mask = BishopRenderTarget::new(8, 8);
        let illumination = BishopRenderTarget::new(8, 8);
        let destination = BishopRenderTarget::new(8, 8);
        let params = EmissionPassParams {
            color: [0.2, 0.4, 0.8],
            intensity: 3.0,
            halo_spread: 24.0,
            pixelated: true,
            pixel_size: 6.0,
            pixel_grid_origin: [11.0, 19.0],
        };

        context
            .apply_emission_pass(&mask, &illumination, &destination, params)
            .expect("the test context should record emission parameters");

        assert_eq!(context.emission_pass_params, vec![params]);
    }

    #[test]
    fn widget_test_context_reports_configured_key_events() {
        let mut context = WidgetTestContext::new();
        context.keys_down.push(KeyCode::LeftControl);
        context.keys_pressed.push(KeyCode::A);
        context.keys_released.push(KeyCode::RightControl);

        assert!(context.is_key_down(KeyCode::LeftControl));
        assert!(context.is_key_pressed(KeyCode::A));
        assert!(context.is_key_released(KeyCode::RightControl));
        assert!(!context.is_key_down(KeyCode::LeftAlt));
        assert!(!context.is_key_pressed(KeyCode::B));
        assert!(!context.is_key_released(KeyCode::RightAlt));
        assert!(context.any_key_pressed());
    }
}
