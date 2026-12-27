//! A model-driven list widget.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};
use etui_render::command::Path;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::model::{ListModel, ModelCommand};
use crate::node::WidgetNode;
use crate::widget::Widget;

pub struct ModelList {
    model: Box<dyn ListModel>,
    selected: Option<usize>,
    row_height: f32,
    rect: Rect,
    on_command: Option<Box<dyn FnMut(ModelCommand)>>,
}

impl std::fmt::Debug for ModelList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("ModelList").field("len", &self.model.len()).field("selected",&self.selected).finish() }
}

impl ModelList {
    #[must_use] pub fn new(model: Box<dyn ListModel>) -> Self { Self { model, selected: None, row_height: 28.0, rect: Rect::ZERO, on_command: None } }
    #[must_use] pub fn selected(mut self, i: usize) -> Self { self.selected = Some(i); self }
    #[must_use] pub fn on_command(mut self, cb: impl FnMut(ModelCommand) + 'static) -> Self { self.on_command = Some(Box::new(cb)); self }
    pub fn model(&self) -> &dyn ListModel { &*self.model }
    pub fn set_model(&mut self, model: Box<dyn ListModel>) { self.model = model; }

    fn row_at(&self, y: f32) -> Option<usize> {
        let y = y - self.rect.y; if y < 0.0 { return None; }
        let i = (y / self.row_height) as usize; if i < self.model.len() { Some(i) } else { None }
    }
    fn emit(&mut self, cmd: ModelCommand) { if let Some(cb)=&mut self.on_command { cb(cmd); } }
}

impl Widget for ModelList {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        constraints.constrain(Size::new(constraints.max.width.max(120.0), (self.model.len() as f32 * self.row_height).max(self.row_height)))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) { self.rect = rect; }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        for i in 0..self.model.len() {
            let y = self.rect.y + i as f32 * self.row_height;
            let row = Rect::new(self.rect.x, y, self.rect.width, self.row_height);
            if Some(i)==self.selected { ctx.painter.fill_rect(row, ctx.theme.accent.with_alpha(35)); }
            let item = self.model.item(i).unwrap_or_else(|| "".into());
            let style = ctx.theme.text_style();
            let shaped = ctx.text.shape(&item.label, &style, None);
            let origin = etui_core::geometry::Point::new(row.x+8.0, row.y + (row.height - shaped.metrics.size.height)/2.0);
            for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
        }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        match event {
            Event::Pointer(p) if p.kind==PointerKind::Down && p.button==Some(PointerButton::Primary) => {
                if let Some(i)=self.row_at(p.position.y) { self.selected=Some(i); self.emit(ModelCommand::Select(i)); ctx.request_focus(ctx.target); ctx.request_redraw(); return EventResult::HANDLED; }
                EventResult::IGNORED
            }
            Event::Keyboard(k) if k.is_pressed() => match &k.key {
                Key::Named(NamedKey::ArrowDown) => { let n=self.model.len(); if n>0 { let i=self.selected.map(|i|(i+1).min(n-1)).unwrap_or(0); self.selected=Some(i); self.emit(ModelCommand::Select(i)); ctx.request_redraw(); return EventResult::HANDLED; } EventResult::IGNORED }
                Key::Named(NamedKey::ArrowUp) => { let n=self.model.len(); if n>0 { let i=self.selected.map(|i|i.saturating_sub(1)).unwrap_or(0); self.selected=Some(i); self.emit(ModelCommand::Select(i)); ctx.request_redraw(); return EventResult::HANDLED; } EventResult::IGNORED }
                Key::Named(NamedKey::Enter) => { if let Some(i)=self.selected { self.emit(ModelCommand::Activate(i)); ctx.request_redraw(); return EventResult::HANDLED; } EventResult::IGNORED }
                _ => EventResult::IGNORED,
            },
            _ => EventResult::IGNORED,
        }
    }
    fn focusable(&self) -> bool { self.model.len() > 0 }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::List; node.label = Some("Model list".into()); }
}
