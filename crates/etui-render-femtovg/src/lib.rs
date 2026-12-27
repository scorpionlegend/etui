//! Render backend scaffold.
//!
//! This crate reserves the integration point for ETUI's [`Renderer`] contract.
//! Full femtovg drawing is tracked on the roadmap.

use etui_render::renderer::{RenderTarget, Renderer};
use etui_render::scene::Scene;

/// Placeholder renderer for the femtovg backend.
#[derive(Debug, Default)]
pub struct FemtovgRenderer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError(pub &'static str);

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.0) }
}
impl std::error::Error for RenderError {}

impl Renderer for FemtovgRenderer {
    type Error = RenderError;
    fn render(&mut self, _scene: &Scene, _target: &RenderTarget) -> Result<(), Self::Error> {
        Err(RenderError("femtovg backend not implemented yet"))
    }
}
