//! A titled container.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::geometry::{Constraints, Edges, Point, Rect, Size};
use etui_render::command::Path;
use etui_render::text::TextStyle;

use crate::context::{LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// A container with a title and border.
#[derive(Clone, Debug)]
pub struct GroupBox {
    title: String,
    padding: Edges,
}

impl GroupBox {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), padding: Edges::new(24.0, 12.0, 12.0, 12.0) }
    }
    #[must_use]
    pub fn padding(mut self, padding: Edges) -> Self { self.padding = padding; self }
}

impl Default for GroupBox {
    fn default() -> Self { Self::new("") }
}

impl Widget for GroupBox {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let inner_max_w = (constraints.max.width - self.padding.horizontal_sum()).max(0.0);
        let inner_max_h = (constraints.max.height - self.padding.vertical_sum()).max(0.0);
        let inner = Constraints::new(Size::ZERO, Size::new(inner_max_w, inner_max_h));
        let mut w: f32 = 0.0;
        let mut h: f32 = 0.0;
        for child in children {
            let s = child.measure(ctx, inner);
            w = w.max(s.width);
            h = h.max(s.height);
        }
        constraints.constrain(Size::new(w + self.padding.horizontal_sum(), h + self.padding.vertical_sum()))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, children: &mut [WidgetNode], rect: Rect) {
        let inner = Rect::new(
            rect.x + self.padding.left,
            rect.y + self.padding.top,
            (rect.width - self.padding.horizontal_sum()).max(0.0),
            (rect.height - self.padding.vertical_sum()).max(0.0),
        );
        for child in children { child.layout(ctx, inner); }
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let r = ctx.rect;
        ctx.painter.stroke_path(&Path::rounded_rect(r, 6.0), 1.0, ctx.theme.border);
        if !self.title.is_empty() {
            let style = TextStyle::new(12.0).with_color(ctx.theme.muted_text).with_weight(600);
            let run = ctx.text.shape(&self.title, &style, None);
            let label_w = run.metrics.size.width.min((r.width - 24.0).max(0.0));
            let label_rect = Rect::new(r.x + 12.0, r.y - 7.0, label_w + 8.0, 14.0);
            ctx.painter.fill_path(&Path::rounded_rect(label_rect, 3.0), ctx.theme.surface);
            ctx.painter.draw_text(Point::new(r.x + 16.0, r.y - 6.0), &run.run);
        }
    }

    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::Panel;
        if !self.title.is_empty() { node.label = Some(self.title.clone()); }
    }
}
