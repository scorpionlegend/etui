//! A simple grid layout.

use etui_core::geometry::{Constraints, Rect, Size};

use crate::context::{LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// A fixed-column grid that lays out children row by row.
pub struct Grid {
    columns: usize,
    spacing: f32,
    row_spacing: f32,
}

impl Grid {
    #[must_use]
    pub fn new(columns: usize) -> Self {
        Self { columns: columns.max(1), spacing: 8.0, row_spacing: 8.0 }
    }
    #[must_use] pub fn spacing(mut self, spacing: f32) -> Self { self.spacing = spacing; self.row_spacing = spacing; self }
    #[must_use] pub fn column_spacing(mut self, spacing: f32) -> Self { self.spacing = spacing; self }
    #[must_use] pub fn row_spacing(mut self, spacing: f32) -> Self { self.row_spacing = spacing; self }
}

impl Widget for Grid {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let cols = self.columns.max(1);
        let total_h_spacing = self.spacing * (cols.saturating_sub(1) as f32);
        let col_w = ((constraints.max.width - total_h_spacing) / cols as f32).max(0.0);
        let child_constraints = Constraints { min: Size::new(0.0, 0.0), max: Size::new(col_w, constraints.max.height) };
        let mut row_h: f32 = 0.0;
        let mut total_h: f32 = 0.0;
        let mut col = 0usize;
        let mut rows = 0usize;
        let len = children.len();
        for (i, child) in children.iter_mut().enumerate() {
            let s = child.measure(ctx, child_constraints);
            row_h = row_h.max(s.height);
            col += 1;
            if col == cols || i + 1 == len {
                total_h += row_h;
                rows += 1;
                row_h = 0.0;
                col = 0;
            }
        }
        if rows > 1 { total_h += self.row_spacing * (rows.saturating_sub(1) as f32); }
        constraints.constrain(Size::new(constraints.max.width, total_h))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, children: &mut [WidgetNode], rect: Rect) {
        let cols = self.columns.max(1);
        let total_h_spacing = self.spacing * (cols.saturating_sub(1) as f32);
        let col_w = ((rect.width - total_h_spacing) / cols as f32).max(0.0);
        let mut x = rect.x;
        let mut y = rect.y;
        let mut col = 0usize;
        let mut row_h: f32 = 0.0;
        let len = children.len();
        for (i, child) in children.iter_mut().enumerate() {
            let h = child.measured_size().height;
            row_h = row_h.max(h);
            child.layout(ctx, Rect::new(x, y, col_w, h));
            col += 1;
            if col == cols || i + 1 == len {
                y += row_h + if i + 1 == len { 0.0 } else { self.row_spacing };
                x = rect.x;
                col = 0;
                row_h = 0.0;
            } else {
                x += col_w + self.spacing;
            }
        }
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::label::Label;
    use crate::node::WidgetNode;
    use crate::theme::Theme;
    use crate::tree::WidgetTree;
    use etui_render::text::SimpleTextSystem;

    #[test]
    fn grid_lays_out_children() {
        let mut tree = WidgetTree::new(
            WidgetNode::new(Grid::new(2).spacing(4.0))
                .child(WidgetNode::new(Label::new("A")))
                .child(WidgetNode::new(Label::new("B")))
                .child(WidgetNode::new(Label::new("C"))),
        );
        let theme = Theme::light();
        let mut text = SimpleTextSystem::default();
        tree.layout(&mut text, &theme, Size::new(200.0, 200.0), 1.0);
        assert!(tree.root().rect().height > 0.0);
    }
}
