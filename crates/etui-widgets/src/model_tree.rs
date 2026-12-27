//! A model-driven tree view.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::model::{ModelCommand, TreeModel};
use crate::node::WidgetNode;
use crate::widget::Widget;

pub struct ModelTreeView {
    model: Box<dyn TreeModel>,
    expanded: std::collections::BTreeSet<usize>,
    selected: Option<usize>,
    row_height: f32,
    indent: f32,
    rect: Rect,
    on_command: Option<Box<dyn FnMut(ModelCommand)>>,
}

impl std::fmt::Debug for ModelTreeView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelTreeView").field("selected", &self.selected).finish()
    }
}

impl ModelTreeView {
    #[must_use]
    pub fn new(model: Box<dyn TreeModel>) -> Self {
        Self { model, expanded: std::collections::BTreeSet::new(), selected: None, row_height: 24.0, indent: 16.0, rect: Rect::ZERO, on_command: None }
    }
    #[must_use] pub fn expanded(mut self, id: usize) -> Self { self.expanded.insert(id); self }
    #[must_use] pub fn on_command(mut self, cb: impl FnMut(ModelCommand) + 'static) -> Self { self.on_command = Some(Box::new(cb)); self }
    pub fn model(&self) -> &dyn TreeModel { &*self.model }
    pub fn set_model(&mut self, model: Box<dyn TreeModel>) { self.model = model; }

    fn visible_rows(&self) -> Vec<(usize, usize, bool)> { // (id, depth, has_children)
        let mut out = Vec::new();
        fn walk(this: &ModelTreeView, id: usize, depth: usize, out: &mut Vec<(usize,usize,bool)>) {
            let children = this.model.children(id);
            let has = !children.is_empty();
            out.push((id, depth, has));
            if has && this.expanded.contains(&id) {
                for c in children { walk(this, c, depth+1, out); }
            }
        }
        for r in self.model.roots() { walk(self, r, 0, &mut out); }
        out
    }
    fn emit(&mut self, cmd: ModelCommand) { if let Some(cb)=&mut self.on_command { cb(cmd); } }
}

impl Widget for ModelTreeView {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let n = self.visible_rows().len();
        constraints.constrain(Size::new(constraints.max.width.max(120.0), (n as f32 * self.row_height).max(self.row_height)))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) { self.rect = rect; }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let rows = self.visible_rows();
        for (i, (id, depth, has_children)) in rows.into_iter().enumerate() {
            let y = self.rect.y + i as f32 * self.row_height;
            let row = Rect::new(self.rect.x, y, self.rect.width, self.row_height);
            if Some(id) == self.selected { ctx.painter.fill_rect(row, ctx.theme.accent.with_alpha(35)); }
            let x = row.x + 8.0 + depth as f32 * self.indent;
            let marker = if has_children { if self.expanded.contains(&id) { "v" } else { ">" } } else { " " };
            let label = format!("{} {}", marker, self.model.label(id));
            let style = ctx.theme.text_style();
            let shaped = ctx.text.shape(&label, &style, None);
            let origin = etui_core::geometry::Point::new(x, row.y + (row.height - shaped.metrics.size.height)/2.0);
            for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
        }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        match event {
            Event::Pointer(p) if p.kind==PointerKind::Down && p.button==Some(PointerButton::Primary) => {
                let y = p.position.y - self.rect.y;
                if y < 0.0 { return EventResult::IGNORED; }
                let idx = (y / self.row_height) as usize;
                let rows = self.visible_rows();
                if let Some((id, _depth, has)) = rows.get(idx).copied() {
                    if has {
                        // toggle if clicking marker area roughly; simple: toggle on click
                        if self.expanded.contains(&id) { self.expanded.remove(&id); } else { self.expanded.insert(id); }
                    }
                    self.selected = Some(id);
                    self.emit(ModelCommand::Select(id));
                    ctx.request_focus(ctx.target); ctx.request_redraw(); return EventResult::HANDLED;
                }
                EventResult::IGNORED
            }
            Event::Keyboard(k) if k.is_pressed() => {
                let rows = self.visible_rows();
                match &k.key {
                    Key::Named(NamedKey::ArrowDown) => {
                        let pos = rows.iter().position(|(id,_,_)| Some(*id)==self.selected).map(|p| (p+1).min(rows.len().saturating_sub(1))).unwrap_or(0);
                        if let Some((id,_,_)) = rows.get(pos).copied() { self.selected=Some(id); self.emit(ModelCommand::Select(id)); ctx.request_redraw(); return EventResult::HANDLED; }
                    }
                    Key::Named(NamedKey::ArrowUp) => {
                        let pos = rows.iter().position(|(id,_,_)| Some(*id)==self.selected).map(|p| p.saturating_sub(1)).unwrap_or(0);
                        if let Some((id,_,_)) = rows.get(pos).copied() { self.selected=Some(id); self.emit(ModelCommand::Select(id)); ctx.request_redraw(); return EventResult::HANDLED; }
                    }
                    Key::Named(NamedKey::ArrowRight) => { if let Some(id)=self.selected { self.expanded.insert(id); ctx.request_redraw(); return EventResult::HANDLED; } }
                    Key::Named(NamedKey::ArrowLeft) => { if let Some(id)=self.selected { if self.expanded.contains(&id) { self.expanded.remove(&id); } ctx.request_redraw(); return EventResult::HANDLED; } }
                    Key::Named(NamedKey::Enter) => { if let Some(id)=self.selected { self.emit(ModelCommand::Activate(id)); ctx.request_redraw(); return EventResult::HANDLED; } }
                    _ => {}
                }
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }
    fn focusable(&self) -> bool { true }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::Tree; node.label = Some("Model tree".into()); }
}
