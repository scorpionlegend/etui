//! Runtime capability reporting.

/// Capabilities reported by a platform backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub clipboard_text: bool,
    pub ime: bool,
    pub file_dialogs: bool,
    pub multiple_windows: bool,
    pub drag_drop: bool,
}
