//! Render backend scaffold.
//!
//! This crate reserves the integration point for ETUI's [`Renderer`] contract.
//! Full wgpu drawing is tracked on the roadmap.

use etui_render::renderer::{RenderTarget, Renderer};
use etui_render::scene::Scene;

/// Placeholder renderer for the wgpu backend.
#[derive(Debug, Default)]
pub struct WgpuRenderer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError(pub &'static str);

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.0) }
}
impl std::error::Error for RenderError {}

impl Renderer for WgpuRenderer {
    type Error = RenderError;
    fn render(&mut self, _scene: &Scene, _target: &RenderTarget) -> Result<(), Self::Error> {
        Err(RenderError("wgpu backend not implemented yet"))
    }
}
