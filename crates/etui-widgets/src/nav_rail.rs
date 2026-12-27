//! A simple vertical navigation rail.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};
use etui_render::command::Path;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// A vertical navigation rail with selectable items.
pub struct NavRail {
    items: Vec<String>,
    selected: usize,
    on_select: Option<Box<dyn FnMut(usize)>>,
    rects: Vec<Rect>,
    hovered: Option<usize>,
    focused: bool,
}

impl std::fmt::Debug for NavRail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NavRail").field("items", &self.items).field("selected", &self.selected).finish()
    }
}

impl NavRail {
    #[must_use]
    pub fn new(items: Vec<String>) -> Self { Self { items, selected: 0, on_select: None, rects: Vec::new(), hovered: None, focused: false } }
    #[must_use] pub fn selected(mut self, index: usize) -> Self { self.selected = index; self }
    #[must_use] pub fn on_select(mut self, cb: impl FnMut(usize) + 'static) -> Self { self.on_select = Some(Box::new(cb)); self }
    #[must_use] pub fn selected_index(&self) -> usize { self.selected }

    fn emit(&mut self, idx: usize) {
        if idx < self.items.len() {
            self.selected = idx;
            if let Some(cb) = &mut self.on_select { cb(idx); }
        }
    }
}

impl Widget for NavRail {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let h = (self.items.len() as f32 * 36.0).max(36.0);
        constraints.constrain(Size::new(160.0_f32.min(constraints.max.width.max(120.0)), h))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) {
        self.rects.clear();
        let mut y = rect.y;
        for _ in &self.items {
            self.rects.push(Rect::new(rect.x, y, rect.width, 36.0));
            y += 36.0;
        }
    }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        for (i, item) in self.items.iter().enumerate() {
            let Some(r) = self.rects.get(i).copied() else { continue; };
            let selected = i == self.selected;
            let hovered = self.hovered == Some(i);
            if selected || hovered {
                let color = if selected { ctx.theme.accent } else { ctx.theme.border };
                ctx.painter.fill_path(&Path::rounded_rect(r, 6.0), color);
            }
            let text_color = if selected { ctx.theme.accent_text } else { ctx.theme.text };
            let style = ctx.theme.text_style().with_color(text_color);
            let shaped = ctx.text.shape(item, &style, None);
            let origin = etui_core::geometry::Point::new(r.x + 12.0, r.y + (r.height - shaped.metrics.size.height) / 2.0);
            for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
        }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        match event {
            Event::Pointer(pointer) => match pointer.kind {
                PointerKind::Move => {
                    let hovered = self.rects.iter().position(|r| r.contains(pointer.position));
                    if hovered != self.hovered { self.hovered = hovered; ctx.request_redraw(); return EventResult::HANDLED; }
                    EventResult::IGNORED
                }
                PointerKind::Down if pointer.button == Some(PointerButton::Primary) => {
                    if let Some(i) = self.rects.iter().position(|r| r.contains(pointer.position)) {
                        self.emit(i); ctx.request_focus(ctx.target); ctx.request_redraw(); return EventResult::HANDLED;
                    }
                    EventResult::IGNORED
                }
                PointerKind::Leave => { if self.hovered.take().is_some() { ctx.request_redraw(); } EventResult::IGNORED }
                _ => EventResult::IGNORED,
            },
            Event::Keyboard(key) if self.focused && key.is_pressed() => {
                let len = self.items.len();
                if len == 0 { return EventResult::IGNORED; }
                let next = match &key.key {
                    Key::Named(NamedKey::ArrowUp) => Some((self.selected + len - 1) % len),
                    Key::Named(NamedKey::ArrowDown) => Some((self.selected + 1) % len),
                    Key::Named(NamedKey::Home) => Some(0),
                    Key::Named(NamedKey::End) => Some(len - 1),
                    _ => None,
                };
                if let Some(i) = next { self.emit(i); ctx.request_redraw(); EventResult::HANDLED } else { EventResult::IGNORED }
            }
            _ => EventResult::IGNORED,
        }
    }
    fn focusable(&self) -> bool { !self.items.is_empty() }
    fn focus_changed(&mut self, focused: bool) { self.focused = focused; }
    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::List;
        node.label = Some("Navigation".into());
    }
}
