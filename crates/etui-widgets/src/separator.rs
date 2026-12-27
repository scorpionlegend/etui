//! A visual separator.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_render::command::Path;

use crate::context::{LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation { Horizontal, Vertical }

/// A horizontal or vertical separator line.
#[derive(Clone, Debug)]
pub struct Separator {
    orientation: Orientation,
    thickness: f32,
}

impl Separator {
    #[must_use] pub fn horizontal() -> Self { Self { orientation: Orientation::Horizontal, thickness: 1.0 } }
    #[must_use] pub fn vertical() -> Self { Self { orientation: Orientation::Vertical, thickness: 1.0 } }
    #[must_use] pub fn thickness(mut self, thickness: f32) -> Self { self.thickness = thickness.max(1.0); self }
}

impl Widget for Separator {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        match self.orientation {
            Orientation::Horizontal => constraints.constrain(Size::new(constraints.max.width.max(1.0), self.thickness)),
            Orientation::Vertical => constraints.constrain(Size::new(self.thickness, constraints.max.height.max(1.0))),
        }
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], _rect: Rect) {}
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        ctx.painter.fill_path(&Path::rounded_rect(ctx.rect, 0.0), ctx.theme.border);
    }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::Generic; node.label = Some("Separator".into()); }
}
