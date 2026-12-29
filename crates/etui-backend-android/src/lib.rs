//! etui-backend-android (minimal host-driven core).
//!
//! Real OS integration requires platform glue (windowing/input/IME/clipboard).
//! This provides a software-rendered frame + event dispatch core.

use etui_core::event::Event;
use etui_core::geometry::Size;
use etui_core::id::WindowId;
use etui_platform::capabilities::PlatformCapabilities;
use etui_platform::platform::{Platform, PlatformApp, PlatformCtx};
use etui_platform::window::PlatformError;
use etui_core::clipboard::{Clipboard, ClipboardError};
use etui_render::renderer::{RenderTarget, Renderer};
use etui_render_software::SoftwareRenderer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameOutput {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
pub struct AndroidBackend {
    size: Size,
    scale: f32,
    capabilities: PlatformCapabilities,
}

impl Default for AndroidBackend {
    fn default() -> Self { Self::new(Size::new(0.0, 0.0), 1.0) }
}

impl AndroidBackend {
    #[must_use]
    pub fn new(size: Size, scale: f32) -> Self {
        Self { size, scale: scale.max(0.1), capabilities: PlatformCapabilities { clipboard_text: false, ime: false, file_dialogs: false, multiple_windows: false, drag_drop: false, native_titlebar_overlay: false } }
    }
    pub fn set_viewport(&mut self, size: Size, scale: f32) { self.size = size; self.scale = scale.max(0.1); }
    #[must_use] pub fn with_capabilities(mut self, capabilities: PlatformCapabilities) -> Self { self.capabilities = capabilities; self }
    pub fn set_capabilities(&mut self, capabilities: PlatformCapabilities) { self.capabilities = capabilities; }
    pub fn render_frame(&self, app: &mut dyn PlatformApp, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<(Vec<u8>, u32, u32), PlatformError> {
        let f = self.render_frame_rgba(app, ctx, window)?;
        Ok((f.rgba, f.width, f.height))
    }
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

impl Platform for AndroidBackend {
    fn run(&mut self, _app: &mut dyn PlatformApp) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported("android backend is host-driven; wire from ndk/glue layer".into()))
    }
    fn capabilities(&self) -> PlatformCapabilities { self.capabilities }
}

/// Host glue hooks (NDK/Activity/JNI layer implements these).
pub trait AndroidGlue {
    fn show_soft_input(&mut self) {}
    fn hide_soft_input(&mut self) {}
    fn set_clipboard_text(&mut self, _text: String) {}
    fn get_clipboard_text(&mut self) -> Option<String> { None }
    fn open_file_dialog(&mut self) {}
    fn save_file_dialog(&mut self) {}
}

/// IME/text event bridge for Android glue to call into ETUI.
#[derive(Clone, Debug, Default)]
pub struct AndroidImeState {
    pub composing: bool,
    pub text: String,
}


/// Clipboard adapter backed by host glue.
pub struct AndroidGlueClipboard<'a, G: AndroidGlue + ?Sized>(pub &'a mut G);
impl<G: AndroidGlue + ?Sized> Clipboard for AndroidGlueClipboard<'_, G> {
    fn read_text(&mut self) -> Result<Option<String>, ClipboardError> {
        Ok(self.0.get_clipboard_text())
    }
    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.0.set_clipboard_text(text.to_owned());
        Ok(())
    }
}
