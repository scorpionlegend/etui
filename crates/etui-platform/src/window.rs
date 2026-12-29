//! Window creation, properties and platform errors.

use std::error::Error;
use std::fmt;
use std::ops::Range;

use etui_core::geometry::{Point, Rect, Size};
use etui_core::id::WindowId;

/// A platform or windowing failure.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlatformError {
    /// The event loop or window is gone.
    WindowClosed,
    /// The platform does not support the requested operation.
    Unsupported(String),
    /// A backend-specific failure.
    Backend(String),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowClosed => write!(formatter, "window is closed"),
            Self::Unsupported(what) => write!(formatter, "unsupported by platform: {what}"),
            Self::Backend(message) => write!(formatter, "platform backend error: {message}"),
        }
    }
}

impl Error for PlatformError {}

/// Preferred window theme hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowTheme {
    /// Follow the operating system.
    System,
    /// Prefer a light appearance.
    Light,
    /// Prefer a dark appearance.
    Dark,
}

/// How the application uses the native title bar area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBarMode {
    /// Use the platform's normal native title bar.
    Native,
    /// Request a native title bar with application content overlaid in the
    /// title-bar area when the platform/backend supports it.
    ///
    /// Backends that do not support this must fall back to [`Self::Native`].
    OverlayContent,
}

/// Options for native title-bar integration.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBarOptions {
    /// Requested title-bar mode.
    pub mode: TitleBarMode,
    /// Preferred height for app content in the title-bar area (logical px).
    pub content_height: f32,
}

impl Default for TitleBarOptions {
    fn default() -> Self {
        Self { mode: TitleBarMode::Native, content_height: 40.0 }
    }
}

/// Metrics reported by the backend for title-bar integration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarMetrics {
    /// Whether app content can be rendered in the native title-bar area.
    pub overlay_supported: bool,
    /// Top inset reserved for the title bar/content area (logical px).
    pub inset_top: f32,
    /// Right inset reserved by native caption buttons (logical px).
    pub caption_buttons_width: f32,
    /// Left inset reserved by native controls (e.g. macOS traffic lights).
    pub leading_inset: f32,
}

impl Default for TitleBarMetrics {
    fn default() -> Self {
        Self { overlay_supported: false, inset_top: 0.0, caption_buttons_width: 0.0, leading_inset: 0.0 }
    }
}

/// Options for creating a window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    /// Window title.
    pub title: String,
    /// Initial size in logical pixels.
    pub size: Size,
    /// Optional minimum size.
    pub min_size: Option<Size>,
    /// Whether the user can resize it.
    pub resizable: bool,
    /// Whether native decorations are shown.
    pub decorations: bool,
    /// Whether the window background is transparent.
    pub transparent: bool,
    /// Preferred native window/theme hint when supported by the backend.
    pub theme: WindowTheme,
    /// Native title-bar integration options.
    pub title_bar: TitleBarOptions,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "ETUI".to_owned(),
            size: Size::new(800.0, 600.0),
            min_size: Some(Size::new(320.0, 240.0)),
            resizable: true,
            decorations: true,
            transparent: false,
            theme: WindowTheme::System,
            title_bar: TitleBarOptions::default(),
        }
    }
}

impl WindowOptions {
    /// Sets the title.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self { self.title = title.into(); self }
    /// Sets the initial size.
    #[must_use]
    pub fn with_size(mut self, size: Size) -> Self { self.size = size; self }
    /// Sets the minimum size.
    #[must_use]
    pub fn with_min_size(mut self, size: Option<Size>) -> Self { self.min_size = size; self }
    /// Sets whether the window is resizable.
    #[must_use]
    pub fn with_resizable(mut self, resizable: bool) -> Self { self.resizable = resizable; self }
    /// Sets whether native decorations are shown.
    #[must_use]
    pub fn with_decorations(mut self, decorations: bool) -> Self { self.decorations = decorations; self }
    /// Sets whether the window is transparent.
    #[must_use]
    pub fn with_transparent(mut self, transparent: bool) -> Self { self.transparent = transparent; self }
    /// Sets the preferred window theme hint.
    #[must_use]
    pub fn with_theme(mut self, theme: WindowTheme) -> Self { self.theme = theme; self }
    /// Sets native title-bar integration options.
    #[must_use]
    pub fn with_title_bar(mut self, title_bar: TitleBarOptions) -> Self { self.title_bar = title_bar; self }
}

pub use etui_core::cursor::CursorIcon;

/// A monitor/display descriptor.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    pub name: Option<String>,
    pub position: Point,
    pub size: Size,
    pub scale_factor: f32,
    pub is_primary: bool,
}

/// Operations on one native window.
///
/// Sizes and rectangles are in logical pixels. The backend is responsible for
/// converting to and from physical pixels using [`WindowBackend::scale_factor`].
pub trait WindowBackend {
    /// The window's ETUI identifier.
    fn id(&self) -> WindowId;

    /// Client-area size in logical pixels.
    fn size(&self) -> Size;

    /// Logical-to-physical scale factor.
    fn scale_factor(&self) -> f32;

    /// Asks the platform for another frame.
    fn request_redraw(&mut self);

    /// Changes the title.
    fn set_title(&mut self, title: &str);

    /// Enables or disables IME input.
    fn set_ime_allowed(&mut self, allowed: bool);

    /// Positions the IME candidate window near the caret.
    fn set_ime_cursor_area(&mut self, area: Rect);

    /// Supplies surrounding text and the selection to the IME.
    fn set_ime_surrounding_text(&mut self, text: Option<&str>, selection: Range<usize>);

    /// Changes the mouse cursor.
    fn set_cursor(&mut self, cursor: CursorIcon);

    /// Returns the window outer position in logical pixels, if available.
    fn outer_position(&self) -> Option<Point> { None }

    /// Moves the window to position in logical pixels.
    fn set_outer_position(&mut self, _position: Point) {}

    /// Lists available monitors, if the backend supports it.
    fn monitors(&self) -> Vec<MonitorInfo> { Vec::new() }

    /// Returns the current monitor, if known.
    fn current_monitor(&self) -> Option<MonitorInfo> { None }

    /// Returns native title-bar integration metrics.
    fn titlebar_metrics(&self) -> TitleBarMetrics { TitleBarMetrics::default() }

    /// Sets logical rectangles that should behave as draggable title-bar areas
    /// when overlay title-bar integration is active. Backends may ignore this.
    fn set_titlebar_drag_rects(&mut self, _rects: &[Rect]) {}

    /// Requests that the window close.
    fn close(&mut self);
}
