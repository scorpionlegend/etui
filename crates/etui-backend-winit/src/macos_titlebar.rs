//! macOS native title-bar integration (best-effort).
//! Uses a transparent titlebar + fullsize content view so app content can render
//! under the title bar while native traffic lights remain visible.

#![cfg(target_os = "macos")]

use etui_platform::window::TitleBarMetrics;
use winit::platform::macos::WindowExtMacOS;
use winit::window::Window;

pub fn apply_overlay(window: &Window, requested_height: f32) -> TitleBarMetrics {
    window.set_titlebar_transparent(true);
    window.set_fullsize_content_view(true);
    // Traffic light position is not exposed by winit; use standard-ish insets.
    let inset_top = requested_height.max(28.0);
    TitleBarMetrics {
        overlay_supported: true,
        inset_top,
        caption_buttons_width: 0.0,
        leading_inset: 72.0, // room for traffic lights
    }
}

pub fn clear_overlay(window: &Window) {
    window.set_titlebar_transparent(false);
    window.set_fullsize_content_view(false);
}
