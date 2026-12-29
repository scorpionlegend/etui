//! Linux native decoration/title-bar integration (best-effort).
//!
//! Linux has no single native title-bar API across X11/Wayland and compositors.
//! ETUI keeps native window decorations by default (safe fallback) and uses
//! winit drag_window() when an overlay drag rect is hit (wired in platform).
//! Full "draw into native title bar while preserving native controls" is not
//! generally available on Linux; CSD would require app-drawn controls.

#![cfg(target_os = "linux")]

use etui_platform::window::TitleBarMetrics;
use winit::window::Window;

/// Best-effort Linux title-bar setup.
/// Returns metrics indicating native fallback (overlay not supported) unless a
/// future backend path provides real decoration integration.
pub fn apply_overlay(_window: &Window, _requested_height: f32) -> TitleBarMetrics {
    // Keep native decorations/title bar. Overlay-content-in-native-titlebar is
    // not reliably supported across Linux compositors.
    TitleBarMetrics::default()
}
