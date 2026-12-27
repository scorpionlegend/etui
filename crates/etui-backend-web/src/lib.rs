//! Web platform backend scaffold.
//!
//! This crate reserves the integration point for an ETUI `Platform`/`WindowBackend`
//! implementation on web/wasm targets. Full runtime parity is tracked on the roadmap.

/// Placeholder marker for the backend scaffold.
#[derive(Debug, Default)]
pub struct BackendScaffold;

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
