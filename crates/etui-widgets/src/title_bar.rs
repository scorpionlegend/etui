//! Native title-bar content layout helper.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::geometry::{Constraints, Rect, Size};

use crate::context::{LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// Layout container for custom content placed in a native title-bar area.
///
/// Reserves leading/trailing inset space for native caption controls.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleBar {
    pub leading_inset: f32,
    pub trailing_inset: f32,
    pub height: f32,
}

impl TitleBar {
    #[must_use]
    pub fn new() -> Self { Self { leading_inset: 0.0, trailing_inset: 0.0, height: 40.0 } }
    #[must_use] pub fn height(mut self, h: f32) -> Self { self.height = h; self }
    #[must_use] pub fn leading_inset(mut self, v: f32) -> Self { self.leading_inset = v; self }
    #[must_use] pub fn trailing_inset(mut self, v: f32) -> Self { self.trailing_inset = v; self }
    /// Sets insets/height from raw title-bar metrics values.
    #[must_use] pub fn metrics(mut self, inset_top: f32, leading_inset: f32, caption_buttons_width: f32) -> Self {
        self.leading_inset = leading_inset;
        self.trailing_inset = caption_buttons_width;
        if inset_top > 0.0 { self.height = inset_top; }
        self
    }
}

impl Widget for TitleBar {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let w = constraints.max.width.max(constraints.min.width);
        let h = self.height.max(0.0);
        let inner = Constraints::new(Size::ZERO, Size::new((w - self.leading_inset - self.trailing_inset).max(0.0), h));
        for child in children { let _ = child.measure(ctx, inner); }
        constraints.constrain(Size::new(w, h))
    }
    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, children: &mut [WidgetNode], rect: Rect) {
        let inner = Rect::new(rect.x + self.leading_inset, rect.y, (rect.width - self.leading_inset - self.trailing_inset).max(0.0), rect.height);
        for child in children { child.layout(ctx, inner); }
    }
    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {}
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::Toolbar; node.label = Some("Title bar".into()); }
}
