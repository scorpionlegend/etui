//! Platform abstraction contracts for ETUI.
//!
//! Concrete backends (for example a `winit` backend) live in separate crates
//! and implement these traits. ETUI Core never depends on a particular
//! windowing library.

#![forbid(unsafe_code)]

pub mod accessibility;
pub mod capabilities;
pub mod dialog;
pub mod platform;
pub mod window;

pub use accessibility::AccessibilityAdapter;
pub use capabilities::PlatformCapabilities;
pub use dialog::{FileDialogOptions, FileFilter};
pub use platform::{Platform, PlatformApp, PlatformCtx, WindowHost};
pub use window::{CursorIcon, MonitorInfo, PlatformError, TitleBarMetrics, TitleBarMode, TitleBarOptions, WindowBackend, WindowOptions, WindowTheme};
