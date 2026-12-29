//! The winit implementation of ETUI's platform contract.

use std::collections::HashMap;

use etui_core::event::{
    DragData, DragDropEvent, Event, FocusEvent, PointerButton, PointerEvent, PointerKind,
    WheelEvent,
};
use etui_core::geometry::Point;
use etui_core::id::WindowId;
use etui_platform::accessibility::AccessibilityAdapter;
use etui_platform::platform::{Platform, PlatformApp, PlatformCtx, WindowHost};
use etui_platform::window::{PlatformError, WindowBackend};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::WindowId as WinitWindowId;

use crate::clipboard::WinitClipboard;
use crate::convert;
#[cfg(target_os = "windows")]
use crate::tsf::TsfThread;
use crate::window::{UserEvent, WinitWindow};

/// ETUI platform backend built on winit.
#[derive(Debug, Default)]
pub struct WinitPlatform;

impl WinitPlatform {
    /// Creates the backend.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Platform for WinitPlatform {
    fn run(&mut self, app: &mut dyn PlatformApp) -> Result<(), PlatformError> {
        let event_loop = EventLoop::<UserEvent>::with_user_event()
            .build()
            .map_err(|error| PlatformError::Backend(error.to_string()))?;
        let proxy = event_loop.create_proxy();
        #[cfg(target_os = "windows")]
        let tsf = TsfThread::new();
        let mut winit_app = WinitApp {
            app,
            windows: HashMap::new(),
            clipboard: WinitClipboard::new(),
            modifiers: ModifiersState::default(),
            cursor_position: Point::ZERO,
            proxy,
            renderer: etui_render_software::SoftwareRenderer::new(),
            font_count: 0,
            #[cfg(target_os = "windows")]
            tsf,
        };
        event_loop
            .run_app(&mut winit_app)
            .map_err(|error| PlatformError::Backend(error.to_string()))
    }
}

struct WinitApp<'a> {
    app: &'a mut dyn PlatformApp,
    windows: HashMap<WindowId, WinitWindow>,
    clipboard: WinitClipboard,
    modifiers: ModifiersState,
    cursor_position: Point,
    proxy: EventLoopProxy<UserEvent>,
    renderer: etui_render_software::SoftwareRenderer,
    font_count: usize,
    #[cfg(target_os = "windows")]
    tsf: Option<TsfThread>,
}

impl WinitApp<'_> {
    fn etui_window_id(&self, window_id: WinitWindowId) -> Option<WindowId> {
        self.windows.iter().find_map(|(id, window)| {
            if window.winit_id() == window_id {
                Some(*id)
            } else {
                None
            }
        })
    }

    fn with_ctx(
        &mut self,
        event_loop: &ActiveEventLoop,
        callback: impl FnOnce(&mut dyn PlatformApp, &mut PlatformCtx<'_>),
    ) {
        let mut host = WinitWindowHost {
            event_loop,
            windows: &mut self.windows,
            proxy: &self.proxy,
            #[cfg(target_os = "windows")]
            tsf: self.tsf.as_ref(),
        };
        let mut ctx = PlatformCtx::new(&mut self.clipboard, &mut host);
        callback(self.app, &mut ctx);
    }

    fn dispatch(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: Event) {
        self.with_ctx(event_loop, |app, ctx| app.event(ctx, window, &event));
    }

    fn drain_ime_events(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
        for _ in 0..8 {
            let events = self
                .windows
                .get(&window)
                .map(WinitWindow::take_ime_events)
                .unwrap_or_default();
            if events.is_empty() {
                break;
            }
            for event in events {
                self.dispatch(event_loop, window, Event::Ime(event));
            }
        }
    }

    fn pointer_event(&self, kind: PointerKind, button: Option<PointerButton>) -> PointerEvent {
        let mut event = PointerEvent::new(self.cursor_position, kind)
            .with_modifiers(convert::modifiers(self.modifiers));
        if let Some(button) = button {
            event = event.with_button(button);
        }
        event
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
        let result = {
            let mut host = WinitWindowHost {
                event_loop,
                windows: &mut self.windows,
                proxy: &self.proxy,
                #[cfg(target_os = "windows")]
                tsf: self.tsf.as_ref(),
            };
            let mut ctx = PlatformCtx::new(&mut self.clipboard, &mut host);
            self.app.redraw_with_damage(&mut ctx, window)
        };

        match result {
            Ok((scene, damage)) => {
                if let Some(win) = self.windows.get(&window) {
                    let size = win.size();
                    let scale = win.scale_factor();
                    let target = etui_render::renderer::RenderTarget::new(size, scale);
                    if let Some(registry) = self.app.font_registry() {
                        let count = registry.len();
                        if count != self.font_count {
                            self.font_count = count;
                            self.renderer.set_resources(Box::new(registry));
                        }
                    }
                    let target_px_w = (size.width * scale).round().max(1.0) as u32;
                    let target_px_h = (size.height * scale).round().max(1.0) as u32;
                    let surface_resized = self.renderer.surface().width() != target_px_w
                        || self.renderer.surface().height() != target_px_h;
                    let full_present = damage.is_empty() || surface_resized;
                    let render_result = if damage.is_empty() {
                        etui_render::renderer::Renderer::render(&mut self.renderer, &scene, &target)
                    } else {
                        // render_damaged() falls back to full render when the surface resized.
                        self.renderer.render_damaged(&scene, &target, &damage)
                    };
                    if render_result.is_ok() {
                        let damage_rect = if full_present {
                            None
                        } else {
                            damage.bounds().map(|r| {
                                etui_core::geometry::Rect::new(
                                    r.x * scale,
                                    r.y * scale,
                                    r.width * scale,
                                    r.height * scale,
                                )
                            })
                        };
                        // None means full repaint/present (required on resize/full damage).
                        present_surface(win.winit_window(), self.renderer.surface(), damage_rect);
                    }
                }
                if let Some(ime) = self.app.ime_context(window)
                    && let Some(window) = self.windows.get_mut(&window)
                {
                    window.set_ime_allowed(ime.allowed);
                    window.set_ime_cursor_area(ime.cursor_area);
                    if let Some(surrounding) = ime.surrounding_text {
                        window.set_ime_surrounding_text(
                            Some(&surrounding.text),
                            surrounding.selection,
                        );
                    }
                } else {
                    println!("backend: no IME context");
                }
            }
            Err(error) => {
                eprintln!("ETUI redraw failed: {error}");
                event_loop.exit();
            }
        }
    }
}

impl ApplicationHandler<UserEvent> for WinitApp<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.with_ctx(event_loop, |app, ctx| app.resumed(ctx));
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.with_ctx(event_loop, |app, ctx| app.suspended(ctx));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Close(id) => {
                self.windows.remove(&id);
                if self.windows.is_empty() {
                    event_loop.exit();
                }
            }
            UserEvent::Redraw(id) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.request_redraw();
                }
            }
            UserEvent::Accessibility(event) => {
                if let Some(id) = self.etui_window_id(event.window_id)
                    && let Some(window) = self.windows.get_mut(&id)
                {
                    window.handle_accesskit_event(event.window_event);
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WinitWindowId,
        event: WindowEvent,
    ) {
        let Some(etui_id) = self.etui_window_id(window_id) else {
            return;
        };
        let scale = self
            .windows
            .get(&etui_id)
            .map_or(1.0, WindowBackend::scale_factor);

        if let Some(window) = self.windows.get_mut(&etui_id) {
            window.process_accessibility_event(&event);
        }

        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.windows.remove(&etui_id);
                if self.windows.is_empty() {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop, etui_id),
            WindowEvent::Resized(size) => {
                let event = Event::Resized(convert::logical_size(size, scale));
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let event = Event::ScaleFactorChanged(scale_factor as f32);
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::Focused(focused) => {
                if focused
                    && let Some(window) = self.windows.get(&etui_id)
                {
                    window.focus_ime();
                }
                let event = Event::Focus(if focused {
                    FocusEvent::Gained
                } else {
                    FocusEvent::Lost
                });
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = convert::logical_position(position, scale);
                if let Some(window) = self.windows.get_mut(&etui_id) {
                    window.set_last_cursor_logical(self.cursor_position);
                }
                let event = Event::Pointer(self.pointer_event(PointerKind::Move, None));
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::CursorEntered { .. } => {
                let event = Event::Pointer(self.pointer_event(PointerKind::Enter, None));
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::CursorLeft { .. } => {
                let event = Event::Pointer(self.pointer_event(PointerKind::Leave, None));
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let kind = match state {
                    ElementState::Pressed => PointerKind::Down,
                    ElementState::Released => PointerKind::Up,
                };
                let button = convert::mouse_button(button);
                // Desktop overlay: start native window drag for title-bar drag rects.
                // Windows is excluded because it uses WM_NCHITTEST subclass handling.
                #[cfg(not(target_os = "windows"))]
                if kind == PointerKind::Down && button == etui_core::event::PointerButton::Primary {
                    if let Some(window) = self.windows.get(&etui_id) {
                        if window.titlebar_drag_hit(self.cursor_position) && window.begin_titlebar_drag() {
                            return;
                        }
                    }
                }
                let event = Event::Pointer(self.pointer_event(kind, Some(button)));
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (delta, unit) = convert::wheel_delta(delta, scale);
                let event = Event::Wheel(WheelEvent {
                    position: self.cursor_position,
                    delta,
                    unit,
                    modifiers: convert::modifiers(self.modifiers),
                });
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                if !is_synthetic {
                    let event = Event::Keyboard(convert::keyboard(
                        event,
                        convert::modifiers(self.modifiers),
                    ));
                    self.dispatch(event_loop, etui_id, event);
                }
            }
            WindowEvent::Ime(ime) => {
                // The TSF text store only owns IME input when its composition
                // sink is active. Otherwise the IME drives legacy messages
                // that winit already delivers here.
                if self
                    .windows
                    .get(&etui_id)
                    .is_some_and(WinitWindow::tsf_composition_active)
                {
                    println!("winit IME ignored because the TSF composition sink is active: {ime:?}");
                } else {
                    let event = Event::Ime(convert::ime(ime));
                    self.dispatch(event_loop, etui_id, event);
                }
            }
            WindowEvent::HoveredFile(path) => {
                let event = Event::DragDrop(DragDropEvent::Enter {
                    position: self.cursor_position,
                    data: DragData {
                        files: vec![path],
                        ..DragData::default()
                    },
                });
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::HoveredFileCancelled => {
                let event = Event::DragDrop(DragDropEvent::Leave);
                self.dispatch(event_loop, etui_id, event);
            }
            WindowEvent::DroppedFile(path) => {
                let event = Event::DragDrop(DragDropEvent::Drop {
                    position: self.cursor_position,
                    data: DragData {
                        files: vec![path],
                        ..DragData::default()
                    },
                });
                self.dispatch(event_loop, etui_id, event);
            }
            _ => {}
        }

        self.drain_ime_events(event_loop, etui_id);
    }
}

struct WinitWindowHost<'a> {
    event_loop: &'a ActiveEventLoop,
    windows: &'a mut HashMap<WindowId, WinitWindow>,
    proxy: &'a EventLoopProxy<UserEvent>,
    #[cfg(target_os = "windows")]
    tsf: Option<&'a TsfThread>,
}

impl WindowHost for WinitWindowHost<'_> {
    fn create_window(
        &mut self,
        options: etui_platform::window::WindowOptions,
    ) -> Result<WindowId, PlatformError> {
        let window = WinitWindow::create(
            self.event_loop,
            options,
            self.proxy.clone(),
            #[cfg(target_os = "windows")]
            self.tsf,
        )?;
        let id = WindowBackend::id(&window);
        self.windows.insert(id, window);

        // Caret blink timer (simple periodic wake).
        let proxy = self.proxy.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(530));
            if proxy.send_event(UserEvent::Redraw(id)).is_err() {
                break;
            }
        });

        Ok(id)
    }

    fn window_mut(&mut self, id: WindowId) -> Option<&mut (dyn WindowBackend + 'static)> {
        self.windows
            .get_mut(&id)
            .map(|window| window as &mut (dyn WindowBackend + 'static))
    }

    fn accessibility(&mut self, id: WindowId) -> Option<&mut (dyn AccessibilityAdapter + 'static)> {
        self.windows
            .get_mut(&id)
            .map(|window| window.accessibility_mut())
    }

    fn open_file_dialog(&mut self, options: etui_platform::dialog::FileDialogOptions) -> Result<Option<std::path::PathBuf>, PlatformError> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = options.title { dialog = dialog.set_title(title); }
        if let Some(dir) = options.starting_directory { dialog = dialog.set_directory(dir); }
        if let Some(name) = options.file_name { dialog = dialog.set_file_name(name); }
        for f in options.filters {
            let exts: Vec<&str> = f.extensions.iter().map(|s| s.as_str()).collect();
            dialog = dialog.add_filter(f.name, &exts);
        }
        Ok(dialog.pick_file())
    }

    fn save_file_dialog(&mut self, options: etui_platform::dialog::FileDialogOptions) -> Result<Option<std::path::PathBuf>, PlatformError> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = options.title { dialog = dialog.set_title(title); }
        if let Some(dir) = options.starting_directory { dialog = dialog.set_directory(dir); }
        if let Some(name) = options.file_name { dialog = dialog.set_file_name(name); }
        for f in options.filters {
            let exts: Vec<&str> = f.extensions.iter().map(|s| s.as_str()).collect();
            dialog = dialog.add_filter(f.name, &exts);
        }
        Ok(dialog.save_file())
    }

    fn pick_folder_dialog(&mut self, options: etui_platform::dialog::FileDialogOptions) -> Result<Option<std::path::PathBuf>, PlatformError> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = options.title { dialog = dialog.set_title(title); }
        if let Some(dir) = options.starting_directory { dialog = dialog.set_directory(dir); }
        Ok(dialog.pick_folder())
    }
}

#[cfg_attr(windows, allow(unsafe_code))]
fn present_surface(window: &winit::window::Window, surface: &etui_render_software::Surface, damage: Option<etui_core::geometry::Rect>) {
    let w = surface.width() as i32;
    let hgt = surface.height() as i32;
    if w <= 0 || hgt <= 0 { return; }
    let (dx, dy, dw, dh) = if let Some(r) = damage {
        let x0 = r.x.floor().max(0.0) as i32;
        let y0 = r.y.floor().max(0.0) as i32;
        let x1 = (r.x + r.width).ceil().min(w as f32) as i32;
        let y1 = (r.y + r.height).ceil().min(hgt as f32) as i32;
        (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    } else {
        (0, 0, w, hgt)
    };
    if dw <= 0 || dh <= 0 { return; }

    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return; };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return; };
        let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        // Convert RGBA to BGRA for damaged region only.
        let mut bits: Vec<u8> = Vec::with_capacity((dw * dh * 4) as usize);
        for y in dy..(dy + dh) {
            for x in dx..(dx + dw) {
                let px = surface.pixels()[((y * w + x) as usize)];
                bits.push(px[2]); bits.push(px[1]); bits.push(px[0]); bits.push(px[3]);
            }
        }
        let bmi = windows_sys::Win32::Graphics::Gdi::BITMAPINFO {
            bmiHeader: windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER {
                biSize: std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32,
                biWidth: dw,
                biHeight: -dh, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: windows_sys::Win32::Graphics::Gdi::BI_RGB as u32,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [windows_sys::Win32::Graphics::Gdi::RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
        };
        unsafe {
            let hdc = windows_sys::Win32::Graphics::Gdi::GetDC(hwnd);
            if hdc.is_null() { return; }
            let _ = windows_sys::Win32::Graphics::Gdi::StretchDIBits(
                hdc,
                dx, dy, dw, dh,
                0, 0, dw, dh,
                bits.as_ptr() as *const _,
                &bmi,
                windows_sys::Win32::Graphics::Gdi::DIB_RGB_COLORS,
                windows_sys::Win32::Graphics::Gdi::SRCCOPY,
            );
            let _ = windows_sys::Win32::Graphics::Gdi::ReleaseDC(hwnd, hdc);
        }
    }

    #[cfg(not(windows))]
    {
        // Cross-platform present via softbuffer (full-frame copy).
        if let (Ok(context),) = (softbuffer::Context::new(window),) {
            if let Ok(mut sb) = softbuffer::Surface::new(&context, window) {
                let _ = sb.resize(std::num::NonZeroU32::new(w as u32).unwrap(), std::num::NonZeroU32::new(hgt as u32).unwrap());
                if let Ok(mut buffer) = sb.buffer_mut() {
                    let pixels = surface.pixels();
                    for y in 0..hgt {
                        for x in 0..w {
                            let px = pixels[((y * w + x) as usize)];
                            buffer[(y * w + x) as usize] = ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32);
                        }
                    }
                    let _ = buffer.present();
                }
            }
        }
    }
}









