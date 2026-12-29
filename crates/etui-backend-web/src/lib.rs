//! Web platform backend (minimal host-driven core).
//!
//! Real browser event loop/DOM/canvas/IME/clipboard bindings require wasm-bindgen/web-sys.
//! This crate provides a host-driven renderer/input bridge that can be wrapped by a wasm layer.

use etui_core::event::Event;
use etui_core::geometry::Size;
use etui_core::id::WindowId;
use etui_platform::capabilities::PlatformCapabilities;
use etui_platform::platform::{Platform, PlatformApp, PlatformCtx};
use etui_platform::window::PlatformError;
use etui_render::renderer::{RenderTarget, Renderer};
use etui_render_software::SoftwareRenderer;

#[cfg(feature = "web-dom")]
pub mod web_dom;

/// Minimal web backend state driven by a browser host layer.
#[derive(Debug, Default)]
pub struct WebBackend {
    size: Size,
    scale: f32,
}

impl WebBackend {
    #[must_use]
    pub fn new(size: Size, scale: f32) -> Self { Self { size, scale: scale.max(0.1) } }

    pub fn set_viewport(&mut self, size: Size, scale: f32) { self.size = size; self.scale = scale.max(0.1); }

    /// Renders one frame to RGBA pixels for a canvas host to upload.
    pub fn render_frame(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<(Vec<u8>, u32, u32), PlatformError> {
        let (scene, _damage) = app.redraw_with_damage(ctx, window)?;
        let mut renderer = SoftwareRenderer::new();
        let target = RenderTarget::new(self.size, self.scale);
        renderer.render(&scene, &target).map_err(|e| PlatformError::Backend(format!("{e:?}")))?;
        let surface = renderer.surface();
        Ok((surface.pixels().iter().flat_map(|p| p.iter().copied()).collect(), surface.width(), surface.height()))
    }

    pub fn dispatch_event(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId, event: &Event) {
        app.event(ctx, window, event);
    }
}

impl Platform for WebBackend {
    fn run(&mut self, _app: &mut dyn PlatformApp) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("web backend is host-driven; use render_frame/dispatch_event from browser glue".into()))
    }
    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities { clipboard_text: false, ime: false, file_dialogs: false, multiple_windows: false, drag_drop: false, native_titlebar_overlay: false }
    }
}

/// Minimal web event/input mapping surface (host-side stub).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebInputState {
    pub pointer_x: f32,
    pub pointer_y: f32,
    pub ime_composing: bool,
}

impl WebInputState {
    #[must_use]
    pub fn new() -> Self { Self::default() }
}
