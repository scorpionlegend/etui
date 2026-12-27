//! Grid layout with spanning and responsive auto-columns.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::geometry::{Constraints, Rect, Size};

use crate::context::{LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// How many columns a [`Grid`] uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridColumns {
    /// Fixed number of columns.
    Fixed(usize),
    /// Responsive: pick as many columns as fit, given a minimum column width.
    Auto { min_column_width: f32, max_columns: usize },
}

impl GridColumns {
    fn resolve(self, available_width: f32, spacing: f32) -> usize {
        match self {
            Self::Fixed(n) => n.max(1),
            Self::Auto { min_column_width, max_columns } => {
                let min_w = min_column_width.max(1.0);
                let max_c = max_columns.max(1);
                // n*min_w + (n-1)*spacing <= available_width
                let mut n = if available_width.is_finite() && available_width > 0.0 {
                    ((available_width + spacing) / (min_w + spacing)).floor() as usize
                } else {
                    1
                };
                if n == 0 { n = 1; }
                n.clamp(1, max_c)
            }
        }
    }
}

/// A grid layout that places children into rows/columns.
///
/// Supports fixed or responsive auto columns, column/row spacing, and
/// per-item spans via [`GridCell`].
pub struct Grid {
    columns: GridColumns,
    spacing: f32,
    row_spacing: f32,
}

impl Grid {
    /// A grid with a fixed number of columns.
    #[must_use]
    pub fn new(columns: usize) -> Self {
        Self { columns: GridColumns::Fixed(columns.max(1)), spacing: 8.0, row_spacing: 8.0 }
    }

    /// A responsive grid that fits as many columns as possible.
    #[must_use]
    pub fn auto(min_column_width: f32) -> Self {
        Self {
            columns: GridColumns::Auto { min_column_width, max_columns: usize::MAX },
            spacing: 8.0,
            row_spacing: 8.0,
        }
    }

    /// Sets fixed column count.
    #[must_use]
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = GridColumns::Fixed(columns.max(1));
        self
    }

    /// Sets responsive auto-column mode.
    #[must_use]
    pub fn auto_columns(mut self, min_column_width: f32, max_columns: usize) -> Self {
        self.columns = GridColumns::Auto { min_column_width, max_columns: max_columns.max(1) };
        self
    }

    /// Sets both column and row spacing.
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self.row_spacing = spacing;
        self
    }

    /// Sets horizontal spacing between columns.
    #[must_use]
    pub fn column_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Sets vertical spacing between rows.
    #[must_use]
    pub fn row_spacing(mut self, spacing: f32) -> Self {
        self.row_spacing = spacing;
        self
    }

    fn resolved_cols(&self, width: f32) -> usize {
        self.columns.resolve(width, self.spacing)
    }
}

#[derive(Clone, Copy, Debug)]
struct Placement {
    col: usize,
    row: usize,
    col_span: usize,
    row_span: usize,
}

fn place_children(children: &[WidgetNode], cols: usize) -> (Vec<Placement>, usize) {
    let cols = cols.max(1);
    // occupancy grid by (row, col)
    let mut occ: Vec<Vec<bool>> = Vec::new();
    let mut placements = Vec::with_capacity(children.len());
    let mut cursor_row = 0usize;
    let mut cursor_col = 0usize;

    let occupied = |occ: &Vec<Vec<bool>>, row: usize, col: usize| -> bool {
        occ.get(row).and_then(|r| r.get(col)).copied().unwrap_or(false)
    };
    let ensure_row = |occ: &mut Vec<Vec<bool>>, row: usize, cols: usize| {
        while occ.len() <= row {
            occ.push(vec![false; cols]);
        }
    };
    let can_place = |occ: &Vec<Vec<bool>>, row: usize, col: usize, cs: usize, rs: usize, cols: usize| -> bool {
        if col + cs > cols { return false; }
        for rr in row..row + rs {
            for cc in col..col + cs {
                if occ.get(rr).and_then(|r| r.get(cc)).copied().unwrap_or(false) {
                    return false;
                }
            }
        }
        true
    };
    let mark = |occ: &mut Vec<Vec<bool>>, row: usize, col: usize, cs: usize, rs: usize, cols: usize| {
        for rr in row..row + rs {
            ensure_row(occ, rr, cols);
            for cc in col..col + cs {
                occ[rr][cc] = true;
            }
        }
    };

    for child in children {
        let (mut cs, mut rs) = child.widget().grid_span();
        if cs == 0 { cs = 1; }
        if rs == 0 { rs = 1; }
        if cs > cols { cs = cols; }
        loop {
            ensure_row(&mut occ, cursor_row, cols);
            if cursor_col >= cols {
                cursor_col = 0;
                cursor_row += 1;
                continue;
            }
            if occupied(&occ, cursor_row, cursor_col) {
                cursor_col += 1;
                continue;
            }
            if can_place(&occ, cursor_row, cursor_col, cs, rs, cols) {
                mark(&mut occ, cursor_row, cursor_col, cs, rs, cols);
                placements.push(Placement { col: cursor_col, row: cursor_row, col_span: cs, row_span: rs });
                cursor_col += cs;
                break;
            }
            cursor_col += 1;
        }
    }

    let row_count = occ.len();
    (placements, row_count)
}

impl Widget for Grid {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let cols = self.resolved_cols(constraints.max.width);
        let (placements, row_count) = place_children(children, cols);
        let total_h_spacing = self.spacing * (cols.saturating_sub(1) as f32);
        let col_w = ((constraints.max.width - total_h_spacing) / cols as f32).max(0.0);

        // measure children and record max height per row (simple: row-span==1 contributes directly;
        // multi-row spans contribute proportionally as a minimum).
        let mut row_heights = vec![0.0f32; row_count];
        for (child, pl) in children.iter_mut().zip(placements.iter()) {
            let span_w = col_w * pl.col_span as f32 + self.spacing * pl.col_span.saturating_sub(1) as f32;
            let child_constraints = Constraints {
                min: Size::new(0.0, 0.0),
                max: Size::new(span_w.max(0.0), constraints.max.height),
            };
            let s = child.measure(ctx, child_constraints);
            if pl.row_span <= 1 {
                if let Some(rh) = row_heights.get_mut(pl.row) { *rh = rh.max(s.height); }
            } else {
                // distribute required height across spanned rows minimally
                let existing: f32 = (pl.row..pl.row + pl.row_span).filter_map(|r| row_heights.get(r).copied()).sum::<f32>()
                    + self.row_spacing * pl.row_span.saturating_sub(1) as f32;
                if s.height > existing {
                    let extra = s.height - existing;
                    let per = extra / pl.row_span as f32;
                    for rr in pl.row..pl.row + pl.row_span {
                        if let Some(rh) = row_heights.get_mut(rr) { *rh += per; }
                    }
                }
            }
        }

        let total_h: f32 = row_heights.iter().sum::<f32>() + self.row_spacing * row_count.saturating_sub(1) as f32;
        // For auto columns, report natural width as min width * cols (or max constraint)
        let natural_w = match self.columns {
            GridColumns::Fixed(_) => constraints.max.width,
            GridColumns::Auto { min_column_width, .. } => {
                let want = min_column_width * cols as f32 + self.spacing * cols.saturating_sub(1) as f32;
                want.min(constraints.max.width)
            }
        };
        constraints.constrain(Size::new(if natural_w.is_finite() { natural_w.max(0.0) } else { constraints.max.width }, total_h.max(0.0)))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, children: &mut [WidgetNode], rect: Rect) {
        let cols = self.resolved_cols(rect.width);
        let (placements, row_count) = place_children(children, cols);
        let total_h_spacing = self.spacing * (cols.saturating_sub(1) as f32);
        let col_w = ((rect.width - total_h_spacing) / cols as f32).max(0.0);

        // recompute row heights from measured sizes
        let mut row_heights = vec![0.0f32; row_count];
        for (child, pl) in children.iter().zip(placements.iter()) {
            let h = child.measured_size().height;
            if pl.row_span <= 1 {
                if let Some(rh) = row_heights.get_mut(pl.row) { *rh = rh.max(h); }
            } else {
                let existing: f32 = (pl.row..pl.row + pl.row_span).filter_map(|r| row_heights.get(r).copied()).sum::<f32>()
                    + self.row_spacing * pl.row_span.saturating_sub(1) as f32;
                if h > existing {
                    let extra = h - existing;
                    let per = extra / pl.row_span as f32;
                    for rr in pl.row..pl.row + pl.row_span {
                        if let Some(rh) = row_heights.get_mut(rr) { *rh += per; }
                    }
                }
            }
        }
        // prefix sums for row y
        let mut row_y = vec![rect.y; row_count];
        let mut acc = rect.y;
        for i in 0..row_count {
            row_y[i] = acc;
            acc += row_heights[i] + if i + 1 == row_count { 0.0 } else { self.row_spacing };
        }

        for (child, pl) in children.iter_mut().zip(placements.iter()) {
            let x = rect.x + pl.col as f32 * (col_w + self.spacing);
            let y = *row_y.get(pl.row).unwrap_or(&rect.y);
            let w = col_w * pl.col_span as f32 + self.spacing * pl.col_span.saturating_sub(1) as f32;
            let h = (pl.row..pl.row + pl.row_span).filter_map(|r| row_heights.get(r).copied()).sum::<f32>()
                + self.row_spacing * pl.row_span.saturating_sub(1) as f32;
            child.layout(ctx, Rect::new(x, y, w.max(0.0), h.max(0.0)));
        }
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {}

    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::Panel;
    }
}

/// A wrapper that gives a child a grid column/row span.
///
/// Use as `WidgetNode::new(GridCell::new(2, 1)).child(real_child)`.
pub struct GridCell {
    col_span: usize,
    row_span: usize,
}

impl GridCell {
    /// Creates a cell span wrapper.
    #[must_use]
    pub fn new(col_span: usize, row_span: usize) -> Self {
        Self { col_span: col_span.max(1), row_span: row_span.max(1) }
    }

    /// Wraps a child node with a grid span.
    #[must_use]
    pub fn wrap(col_span: usize, row_span: usize, child: WidgetNode) -> WidgetNode {
        WidgetNode::new(Self::new(col_span, row_span)).child(child)
    }
}

impl Widget for GridCell {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, children: &mut [WidgetNode], constraints: Constraints) -> Size {
        if let Some(child) = children.first_mut() {
            child.measure(ctx, constraints)
        } else {
            Size::ZERO
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, children: &mut [WidgetNode], rect: Rect) {
        if let Some(child) = children.first_mut() {
            child.layout(ctx, rect);
        }
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {}

    fn grid_span(&self) -> (usize, usize) {
        (self.col_span.max(1), self.row_span.max(1))
    }

    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::Generic;
    }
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

    #[test]
    fn grid_auto_columns_responsive() {
        let mut tree = WidgetTree::new(
            WidgetNode::new(Grid::auto(80.0).spacing(0.0))
                .child(WidgetNode::new(Label::new("A")))
                .child(WidgetNode::new(Label::new("B")))
                .child(WidgetNode::new(Label::new("C")))
                .child(WidgetNode::new(Label::new("D"))),
        );
        let theme = Theme::light();
        let mut text = SimpleTextSystem::default();
        tree.layout(&mut text, &theme, Size::new(160.0, 200.0), 1.0);
        // with min 80 and width 160, should fit 2 columns => 2 rows
        let children = tree.root().children();
        // second row y should be below first row
        assert!(children[2].rect().y >= children[0].rect().y);
        assert_eq!(children[0].rect().x, children[2].rect().x);
    }

    #[test]
    fn grid_span_places_wide_item() {
        let mut tree = WidgetTree::new(
            WidgetNode::new(Grid::new(3).spacing(0.0))
                .child(GridCell::wrap(2, 1, WidgetNode::new(Label::new("wide"))))
                .child(WidgetNode::new(Label::new("C")))
                .child(WidgetNode::new(Label::new("D"))),
        );
        let theme = Theme::light();
        let mut text = SimpleTextSystem::default();
        tree.layout(&mut text, &theme, Size::new(300.0, 200.0), 1.0);
        let wide = tree.root().children()[0].rect();
        let c = tree.root().children()[1].rect();
        let d = tree.root().children()[2].rect();
        assert!(wide.width > c.width); // spans 2 cols
        assert!((wide.y - c.y).abs() < 0.1); // same row
        assert!(d.y > c.y); // wrapped to next row
        assert!((d.x - wide.x).abs() < 0.1);
    }
}
