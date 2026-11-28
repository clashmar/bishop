pub const PADDING: f32 = 20.0;
pub const SPACING: f32 = 10.0;
pub const INSET: f32 = 10.0;
pub const BTN_HEIGHT: f32 = 30.0;
pub const INPUT_HEIGHT: f32 = 30.0;
pub const MARGIN: f32 = 30.0;
pub const CHECKBOX_SIZE: f32 = 20.0;
pub const MENU_PANEL_HEIGHT: f32 = 48.0;

/// Constants used by the inspector shell and property panes.
pub mod world_grid {
    /// Minimum grid size accepted by world-grid controls.
    pub const MIN_GRID_SIZE: f32 = 8.0;
    /// Maximum grid size accepted by world-grid controls.
    pub const MAX_GRID_SIZE: f32 = 64.0;
}

pub mod inspector {
    pub const HEADER_BUTTON_Y: f32 = super::INSET;
    pub const HEADER_HEIGHT: f32 = super::BTN_HEIGHT + super::INSET * 2.0;
    pub const ACTION_BUTTON_SIZE: f32 = 24.0;
    pub const ACTION_STRIP_HEIGHT: f32 = ACTION_BUTTON_SIZE;
    pub const CONTENT_TOP_OFFSET: f32 = HEADER_HEIGHT + ACTION_STRIP_HEIGHT;
    pub const ACTION_BUTTON_GAP: f32 = 4.0;
    pub const WIDTH: f32 = 350.0;
    pub const EDGE_GAP: f32 = 20.0;
    pub const STRIP_WIDTH: f32 = 14.0;
}

/// Style class names used by editor widgets.
pub mod classes {
    /// Text drawn on panel-colored surfaces.
    pub const PANEL_TEXT: &str = "panel-text";
}
