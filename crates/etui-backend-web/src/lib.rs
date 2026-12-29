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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameOutput {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Minimal web backend state driven by a browser host layer.
#[derive(Debug)]
pub struct WebBackend {
    size: Size,
    scale: f32,
    capabilities: PlatformCapabilities,
}

impl Default for WebBackend {
    fn default() -> Self { Self::new(Size::new(0.0, 0.0), 1.0) }
}

impl WebBackend {
    #[must_use]
    pub fn new(size: Size, scale: f32) -> Self { Self { size, scale: scale.max(0.1), capabilities: PlatformCapabilities { clipboard_text: false, ime: false, file_dialogs: false, multiple_windows: false, drag_drop: false, native_titlebar_overlay: false } } }

    pub fn set_viewport(&mut self, size: Size, scale: f32) { self.size = size; self.scale = scale.max(0.1); }
    #[must_use] pub fn with_capabilities(mut self, capabilities: PlatformCapabilities) -> Self { self.capabilities = capabilities; self }
    pub fn set_capabilities(&mut self, capabilities: PlatformCapabilities) { self.capabilities = capabilities; }

    /// Renders one frame to RGBA pixels for a canvas host to upload.
    pub fn render_frame(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<(Vec<u8>, u32, u32), PlatformError> {
        let f = self.render_frame_rgba(app, ctx, window)?;
        Ok((f.rgba, f.width, f.height))
    }

    /// Renders one frame to RGBA pixels for a canvas host to upload.
    pub fn render_frame_rgba(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<FrameOutput, PlatformError> {
        let (scene, _damage) = app.redraw_with_damage(ctx, window)?;
        let mut renderer = SoftwareRenderer::new();
        let target = RenderTarget::new(self.size, self.scale);
        renderer.render(&scene, &target).map_err(|e| PlatformError::Backend(format!("{e:?}")))?;
        let surface = renderer.surface();
        Ok(FrameOutput { rgba: surface.pixels().iter().flat_map(|p| p.iter().copied()).collect(), width: surface.width(), height: surface.height() })
    }

    pub fn dispatch_event(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId, event: &Event) {
        app.event(ctx, window, event);
    }
}

impl Platform for WebBackend {
    fn run(&mut self, _app: &mut dyn PlatformApp) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("web backend is host-driven; use render_frame/dispatch_event from browser glue".into()))
    }
    fn capabilities(&self) -> PlatformCapabilities { self.capabilities }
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

/// Host-driven web runtime helper (for wasm/browser glue).
pub struct WebRuntime {
    backend: WebBackend,
}

impl WebRuntime {
    #[must_use]
    pub fn new(size: Size, scale: f32) -> Self { Self { backend: WebBackend::new(size, scale) } }
    #[must_use] pub fn backend(&self) -> &WebBackend { &self.backend }
    pub fn backend_mut(&mut self) -> &mut WebBackend { &mut self.backend }
    pub fn set_viewport(&mut self, size: Size, scale: f32) { self.backend.set_viewport(size, scale); }
    pub fn dispatch(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId, event: &Event) {
        self.backend.dispatch_event(app, ctx, window, event);
    }
    pub fn render(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<FrameOutput, PlatformError> {
        self.backend.render_frame_rgba(app, ctx, window)
    }
}
