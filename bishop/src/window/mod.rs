//! Window and screen dimension operations.

mod cursor_icon;
mod display_mode;
mod window_config;

pub use cursor_icon::*;
pub use display_mode::*;
pub use window_config::*;

/// Trait for screen/window information and control.
pub trait Window {
    /// Returns the current screen/window width in logical pixels.
    fn screen_width(&self) -> f32;

    /// Returns the current screen/window height in logical pixels.
    fn screen_height(&self) -> f32;

    /// Sets the mouse cursor icon.
    fn set_cursor_icon(&mut self, icon: CursorIcon);

    /// Toggles fullscreen mode and returns the new state.
    fn toggle_fullscreen(&mut self) -> bool;

    /// Returns display modes supported by the current monitor.
    fn available_display_modes(&self) -> Vec<DisplayMode>;

    /// Applies a preferred mode and returns the mode actually selected.
    fn set_window_mode(&mut self, mode: WindowMode, width: u32, height: u32) -> WindowMode;

    /// Returns whether the window is currently in fullscreen mode.
    fn is_fullscreen(&self) -> bool;

    /// Returns the display scale factor (DPI scaling).
    fn scale_factor(&self) -> f32;
}
