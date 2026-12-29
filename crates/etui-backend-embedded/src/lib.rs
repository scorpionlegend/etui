//! Embedded/framebuffer backend (minimal).
//!
//! This provides a simple CPU-rendered framebuffer loop integration point.
//! A host (RTOS/firmware/SDL shim) owns the event loop and presents pixels.

use etui_core::event::Event;
use etui_core::geometry::Size;
use etui_core::id::WindowId;
use etui_platform::capabilities::PlatformCapabilities;
use etui_platform::platform::{Platform, PlatformApp, PlatformCtx};
use etui_platform::window::PlatformError;
use etui_render::renderer::{RenderTarget, Renderer};
use etui_render_software::SoftwareRenderer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameOutput {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Minimal framebuffer backend driven by the host.
#[derive(Debug)]
pub struct EmbeddedBackend {
    size: Size,
    scale: f32,
    capabilities: PlatformCapabilities,
}

impl Default for EmbeddedBackend {
    fn default() -> Self { Self::new(Size::new(0.0, 0.0), 1.0) }
}

impl EmbeddedBackend {
    #[must_use]
    pub fn new(size: Size, scale: f32) -> Self { Self { size, scale: scale.max(0.1), capabilities: PlatformCapabilities { clipboard_text: false, ime: false, file_dialogs: false, multiple_windows: false, drag_drop: false, native_titlebar_overlay: false } }
    }
    #[must_use] pub fn with_capabilities(mut self, capabilities: PlatformCapabilities) -> Self { self.capabilities = capabilities; self }
    pub fn set_capabilities(&mut self, capabilities: PlatformCapabilities) { self.capabilities = capabilities; }

    /// Renders one frame for `window` and returns RGBA pixels + width/height.
    pub fn render_frame(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<(Vec<u8>, u32, u32), PlatformError> {
        let f = self.render_frame_rgba(app, ctx, window)?;
        Ok((f.rgba, f.width, f.height))
    }

    /// Renders one frame for `window` and returns RGBA pixels + width/height.
    pub fn render_frame_rgba(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<FrameOutput, PlatformError> {
        let (scene, _damage) = app.redraw_with_damage(ctx, window)?;
        let mut renderer = SoftwareRenderer::new();
        let target = RenderTarget::new(self.size, self.scale);
        renderer.render(&scene, &target).map_err(|e| PlatformError::Backend(format!("{e:?}")))?;
        let surface = renderer.surface();
        Ok(FrameOutput { rgba: surface.pixels().iter().flat_map(|p| p.iter().copied()).collect(), width: surface.width(), height: surface.height() })
    }

    /// Dispatches an event to the app.
    pub fn dispatch_event(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId, event: &Event) {
        app.event(ctx, window, event);
    }
}

impl Platform for EmbeddedBackend {
    fn run(&mut self, _app: &mut dyn PlatformApp) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("embedded backend is host-driven; call render_frame/dispatch_event".into()))
    }
    fn capabilities(&self) -> PlatformCapabilities { self.capabilities }
}
