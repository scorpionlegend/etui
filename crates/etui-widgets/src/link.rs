//! A hyperlink-style text control.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::cursor::CursorIcon;
use etui_core::event::{Event, EventResult, PointerKind};
use etui_core::geometry::{Constraints, Point, Rect, Size};
use etui_render::text::TextStyle;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// A clickable link label.
#[derive(Clone, Debug)]
pub struct Link {
    text: String,
    url: Option<String>,
}

impl Link {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self { Self { text: text.into(), url: None } }
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self { self.url = Some(url.into()); self }
    #[must_use]
    pub fn text_value(&self) -> &str { &self.text }
    #[must_use]
    pub fn url_value(&self) -> Option<&str> { self.url.as_deref() }
}

impl Widget for Link {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let style = TextStyle::new(ctx.theme.font_size).with_color(ctx.theme.accent);
        let run = ctx.text.shape(&self.text, &style, None);
        constraints.constrain(Size::new(run.metrics.size.width, run.metrics.size.height.max(18.0)))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], _rect: Rect) {}
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let style = TextStyle::new(ctx.theme.font_size).with_color(ctx.theme.accent);
        let run = ctx.text.shape(&self.text, &style, None);
        let w = run.metrics.size.width;
        let h = run.metrics.size.height;
        ctx.painter.draw_text(Point::new(ctx.rect.x, ctx.rect.y), &run.run);
        let y = ctx.rect.y + h - 2.0;
        ctx.painter.fill_path(&etui_render::command::Path::rounded_rect(Rect::new(ctx.rect.x, y, w, 1.0), 0.0), ctx.theme.accent);
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        match event {
            Event::Pointer(p) if p.kind == PointerKind::Move || p.kind == PointerKind::Down => {
                if ctx.rect.contains(p.position) {
                    ctx.set_cursor(CursorIcon::Pointer);
                    if p.kind == PointerKind::Down { return EventResult::HANDLED; }
                }
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }
    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::Button;
        node.label = Some(self.text.clone());
    }
}
