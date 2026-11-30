use super::window_config::WindowMode;
use std::collections::HashMap;

/// A display resolution and refresh rate supported by the current monitor.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DisplayMode {
    /// Display width in physical pixels.
    pub width: u32,
    /// Display height in physical pixels.
    pub height: u32,
    /// Refresh rate in millihertz.
    pub refresh_rate_millihertz: u32,
}

/// Deduplicates monitor modes by dimensions and sorts them by width then height.
pub fn normalize_display_modes(modes: impl IntoIterator<Item = DisplayMode>) -> Vec<DisplayMode> {
    let mut highest_refresh_by_size: HashMap<(u32, u32), u32> = HashMap::new();
    for mode in modes {
        highest_refresh_by_size
            .entry((mode.width, mode.height))
            .and_modify(|refresh_rate| *refresh_rate = (*refresh_rate).max(mode.refresh_rate_millihertz))
            .or_insert(mode.refresh_rate_millihertz);
    }

    let mut modes: Vec<_> = highest_refresh_by_size
        .into_iter()
        .map(|((width, height), refresh_rate_millihertz)| DisplayMode {
            width,
            height,
            refresh_rate_millihertz,
        })
        .collect();
    modes.sort_by_key(|mode| (mode.width, mode.height));
    modes
}

/// Resolves an exclusive preference or falls back to borderless when unavailable.
pub fn resolve_window_mode(
    preferred_mode: WindowMode,
    width: u32,
    height: u32,
    available_modes: &[DisplayMode],
) -> (WindowMode, Option<DisplayMode>) {
    if preferred_mode != WindowMode::ExclusiveFullscreen {
        return (preferred_mode, None);
    }

    normalize_display_modes(available_modes.iter().copied())
        .into_iter()
        .find(|mode| mode.width == width && mode.height == height)
        .map(|mode| (WindowMode::ExclusiveFullscreen, Some(mode)))
        .unwrap_or((WindowMode::BorderlessFullscreen, None))
}

#[cfg(test)]
mod tests {
    use super::{normalize_display_modes, resolve_window_mode, DisplayMode};
    use crate::window::WindowMode;

    #[test]
    fn unsupported_exclusive_resolution_falls_back_to_borderless() {
        let (mode, display_mode) = resolve_window_mode(
            WindowMode::ExclusiveFullscreen,
            1280,
            720,
            &[DisplayMode { width: 1920, height: 1080, refresh_rate_millihertz: 60000 }],
        );

        assert_eq!(mode, WindowMode::BorderlessFullscreen);
        assert_eq!(display_mode, None);
    }

    #[test]
    fn display_modes_deduplicate_dimensions_and_keep_highest_refresh_rate() {
        let modes = normalize_display_modes([
            DisplayMode { width: 1920, height: 1080, refresh_rate_millihertz: 60000 },
            DisplayMode { width: 1280, height: 720, refresh_rate_millihertz: 60000 },
            DisplayMode { width: 1920, height: 1080, refresh_rate_millihertz: 144000 },
        ]);

        assert_eq!(modes, vec![
            DisplayMode { width: 1280, height: 720, refresh_rate_millihertz: 60000 },
            DisplayMode { width: 1920, height: 1080, refresh_rate_millihertz: 144000 },
        ]);
    }
}
