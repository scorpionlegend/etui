//! etui-backend-ios (minimal host-driven core).
//!
//! Real OS integration requires platform glue (windowing/input/IME/clipboard).
//! This provides a software-rendered frame + event dispatch core.

use etui_core::event::Event;
use etui_core::geometry::Size;
use etui_core::id::WindowId;
use etui_platform::capabilities::PlatformCapabilities;
use etui_platform::platform::{Platform, PlatformApp, PlatformCtx};
use etui_platform::window::PlatformError;
use etui_render::renderer::{RenderTarget, Renderer};
use etui_render_software::SoftwareRenderer;

#[derive(Debug, Default)]
pub struct IosBackend {
    size: Size,
    scale: f32,
}

impl IosBackend {
    #[must_use]
    pub fn new(size: Size, scale: f32) -> Self { Self { size, scale: scale.max(0.1) } }
    pub fn set_viewport(&mut self, size: Size, scale: f32) { self.size = size; self.scale = scale.max(0.1); }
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

impl Platform for IosBackend {
    fn run(&mut self, _app: &mut dyn PlatformApp) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("ios backend is host-driven; wire from UIKit/AppKit glue layer".into()))
    }
    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities { clipboard_text: false, ime: false, file_dialogs: false, multiple_windows: false, drag_drop: false }
    }
}

/// Host glue hooks (UIKit/AppDelegate/Swift layer implements these).
pub trait IosGlue {
    fn show_keyboard(&mut self) {}
    fn hide_keyboard(&mut self) {}
    fn set_clipboard_text(&mut self, _text: String) {}
    fn get_clipboard_text(&mut self) -> Option<String> { None }
    fn present_open_dialog(&mut self) {}
    fn present_save_dialog(&mut self) {}
}

/// IME/text event bridge for iOS glue to call into ETUI.
#[derive(Clone, Debug, Default)]
pub struct IosImeState {
    pub composing: bool,
    pub marked_text: String,
}
