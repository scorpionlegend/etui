//! Linux native decoration/title-bar integration (best-effort).
//!
//! Linux has no single native title-bar API across X11/Wayland and compositors.
//! For overlay mode we use CSD (client-side decorations): disable native
//! decorations and let the app draw title-bar content/controls. Dragging is
//! handled via winit::window::Window::drag_window() (wired in platform).
//! This preserves a usable custom title bar, but caption controls are app-drawn
//! (not native) because native controls cannot be preserved in a cross-compositor
//! overlay.

#![cfg(target_os = "linux")]

use etui_platform::window::TitleBarMetrics;
use winit::window::Window;

/// Best-effort Linux title-bar setup.
/// Uses CSD when overlay is requested: removes native decorations and returns
/// overlay metrics so the app can render its own title bar.
pub fn apply_overlay(window: &Window, requested_height: f32) -> TitleBarMetrics {
    window.set_decorations(false);
    TitleBarMetrics {
        overlay_supported: true,
        inset_top: requested_height.max(0.0),
        caption_buttons_width: 0.0,
        leading_inset: 0.0,
    }
}
