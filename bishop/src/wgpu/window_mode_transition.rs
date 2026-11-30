use crate::window::WindowMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct WindowModeRequest {
    pub(super) mode: WindowMode,
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Default)]
pub(super) struct DeferredWindowMode {
    pending: Option<WindowModeRequest>,
}

impl DeferredWindowMode {
    pub(super) fn defer_while_surface_active(
        &mut self,
        surface_active: bool,
        request: WindowModeRequest,
    ) -> bool {
        if !surface_active {
            return false;
        }
        self.pending = Some(request);
        true
    }

    pub(super) fn take_after_present(&mut self) -> Option<WindowModeRequest> {
        self.pending.take()
    }
}

#[cfg(test)]
mod tests {
    use super::{DeferredWindowMode, WindowModeRequest};
    use crate::window::WindowMode;

    #[test]
    fn active_surface_defers_mode_change_until_after_present() {
        let request = WindowModeRequest {
            mode: WindowMode::BorderlessFullscreen,
            width: 1280,
            height: 720,
        };
        let mut deferred = DeferredWindowMode::default();

        assert!(deferred.defer_while_surface_active(true, request));
        assert_eq!(deferred.take_after_present(), Some(request));
    }

    #[test]
    fn idle_surface_allows_immediate_mode_change() {
        let request = WindowModeRequest {
            mode: WindowMode::Windowed,
            width: 800,
            height: 600,
        };
        let mut deferred = DeferredWindowMode::default();

        assert!(!deferred.defer_while_surface_active(false, request));
        assert_eq!(deferred.take_after_present(), None);
    }
}
