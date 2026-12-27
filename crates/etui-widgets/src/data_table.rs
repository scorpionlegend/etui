//! A simple data-driven table with sorting and selection.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};
use etui_render::command::Path;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

pub trait TableModel {
    fn column_count(&self) -> usize;
    fn row_count(&self) -> usize;
    fn header(&self, col: usize) -> String;
    fn cell(&self, row: usize, col: usize) -> String;
    fn set_cell(&mut self, _row: usize, _col: usize, _value: String) -> bool { false }
    fn sort_by(&mut self, col: usize, ascending: bool) {
        let _ = (col, ascending);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VecTableModel {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl VecTableModel {
    #[must_use]
    pub fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self { Self { headers, rows } }
}

impl TableModel for VecTableModel {
    fn column_count(&self) -> usize { self.headers.len() }
    fn row_count(&self) -> usize { self.rows.len() }
    fn header(&self, col: usize) -> String { self.headers.get(col).cloned().unwrap_or_default() }
    fn cell(&self, row: usize, col: usize) -> String { self.rows.get(row).and_then(|r| r.get(col)).cloned().unwrap_or_default() }
    fn set_cell(&mut self, row: usize, col: usize, value: String) -> bool {
        if let Some(r) = self.rows.get_mut(row) {
            if col >= r.len() { r.resize(col + 1, String::new()); }
            r[col] = value;
            true
        } else { false }
    }
    fn sort_by(&mut self, col: usize, ascending: bool) {
        self.rows.sort_by(|a,b| {
            let av = a.get(col).map(|s| s.as_str()).unwrap_or("");
            let bv = b.get(col).map(|s| s.as_str()).unwrap_or("");
            let ord = av.partial_cmp(bv).unwrap_or(std::cmp::Ordering::Equal);
            if ascending { ord } else { ord.reverse() }
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortState { pub column: usize, pub ascending: bool }

/// Data table backed by a [`TableModel`].
pub struct DataTable {
    model: Box<dyn TableModel>,
    selected: Option<usize>,
    sort: Option<SortState>,
    on_select: Option<Box<dyn FnMut(usize)>>,
    on_edit: Option<Box<dyn FnMut(usize, usize, String)>>,
    editing: Option<(usize, usize, String)>,
    row_height: f32,
    header_height: f32,
    rect: Rect,
}

impl std::fmt::Debug for DataTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataTable").field("rows", &self.model.row_count()).field("cols", &self.model.column_count()).field("selected", &self.selected).finish()
    }
}

impl DataTable {
    #[must_use]
    pub fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self {
        Self::from_model(Box::new(VecTableModel::new(headers, rows)))
    }
    #[must_use]
    pub fn from_model(model: Box<dyn TableModel>) -> Self {
        Self { model, selected: None, sort: None, on_select: None, on_edit: None, editing: None, row_height: 28.0, header_height: 30.0, rect: Rect::ZERO }
    }
    #[must_use] pub fn selected(mut self, row: usize) -> Self { self.selected = Some(row); self }
    #[must_use] pub fn on_select(mut self, cb: impl FnMut(usize) + 'static) -> Self { self.on_select = Some(Box::new(cb)); self }
    #[must_use] pub fn on_edit(mut self, cb: impl FnMut(usize, usize, String) + 'static) -> Self { self.on_edit = Some(Box::new(cb)); self }
    pub fn model(&self) -> &dyn TableModel { &*self.model }
    pub fn model_mut(&mut self) -> &mut dyn TableModel { &mut *self.model }
    pub fn set_model(&mut self, model: Box<dyn TableModel>) { self.model = model; self.selected = None; self.editing = None; }

    fn col_width(&self, total: f32) -> f32 {
        let cols = self.model.column_count().max(1);
        (total / cols as f32).max(40.0)
    }
    fn row_at(&self, y: f32) -> Option<usize> {
        let y = y - self.rect.y - self.header_height;
        if y < 0.0 { return None; }
        let idx = (y / self.row_height) as usize;
        if idx < self.model.row_count() { Some(idx) } else { None }
    }
    fn col_at(&self, x: f32) -> Option<usize> {
        let x = x - self.rect.x;
        if x < 0.0 { return None; }
        let idx = (x / self.col_width(self.rect.width)) as usize;
        if idx < self.model.column_count() { Some(idx) } else { None }
    }
    fn sort(&mut self, col: usize) {
        let asc = match &self.sort { Some(s) if s.column == col => !s.ascending, _ => true };
        self.sort = Some(SortState { column: col, ascending: asc });
        self.model.sort_by(col, asc);
    }
    fn commit_edit(&mut self) {
        if let Some((r,c,val)) = self.editing.take() {
            if self.model.set_cell(r,c,val.clone()) {
                if let Some(cb) = &mut self.on_edit { cb(r,c,val); }
            }
        }
    }
}

impl Widget for DataTable {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let h = self.header_height + self.model.row_count() as f32 * self.row_height;
        constraints.constrain(Size::new(constraints.max.width.max(200.0), h.max(60.0)))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) { self.rect = rect; }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let r = self.rect;
        ctx.painter.fill_path(&Path::rounded_rect(r, 4.0), ctx.theme.surface);
        ctx.painter.stroke_path(&Path::rounded_rect(r, 4.0), 1.0, ctx.theme.border);
        let cols = self.model.column_count().max(1);
        let cw = self.col_width(r.width);
        ctx.painter.fill_rect(Rect::new(r.x, r.y, r.width, self.header_height), ctx.theme.background);
        for c in 0..cols {
            let x = r.x + c as f32 * cw;
            let mut label = self.model.header(c);
            if let Some(s) = &self.sort { if s.column == c { label.push_str(if s.ascending { " ▲" } else { " ▼" }); } }
            let style = ctx.theme.text_style();
            let shaped = ctx.text.shape(&label, &style, None);
            let origin = etui_core::geometry::Point::new(x + 8.0, r.y + (self.header_height - shaped.metrics.size.height)/2.0);
            for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
        }
        for i in 0..self.model.row_count() {
            let y = r.y + self.header_height + i as f32 * self.row_height;
            if Some(i) == self.selected { ctx.painter.fill_rect(Rect::new(r.x, y, r.width, self.row_height), ctx.theme.accent.with_alpha(35)); }
            for c in 0..cols {
                let x = r.x + c as f32 * cw;
                let text = if let Some((er,ec,val)) = &self.editing { if *er==i && *ec==c { val.clone() } else { self.model.cell(i,c) } } else { self.model.cell(i,c) };
                let style = ctx.theme.text_style();
                let shaped = ctx.text.shape(&text, &style, None);
                let origin = etui_core::geometry::Point::new(x + 8.0, y + (self.row_height - shaped.metrics.size.height)/2.0);
                for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
            }
        }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        match event {
            Event::Pointer(pointer) => match pointer.kind {
                PointerKind::Down if pointer.button == Some(PointerButton::Primary) => {
                    let local_y = pointer.position.y - self.rect.y;
                    if local_y >= 0.0 && local_y <= self.header_height {
                        if let Some(col) = self.col_at(pointer.position.x) { self.sort(col); ctx.request_redraw(); return EventResult::HANDLED; }
                    }
                    if let Some(row) = self.row_at(pointer.position.y) {
                        if self.selected == Some(row) {
                            if let Some(col) = self.col_at(pointer.position.x) { self.editing = Some((row, col, self.model.cell(row,col))); }
                        } else {
                            self.commit_edit();
                            self.selected = Some(row);
                            if let Some(cb) = &mut self.on_select { cb(row); }
                        }
                        ctx.request_focus(ctx.target);
                        ctx.request_redraw();
                        return EventResult::HANDLED;
                    }
                    EventResult::IGNORED
                }
                _ => EventResult::IGNORED,
            },
            Event::Keyboard(key) if key.is_pressed() => {
                if let Some((_,_,buf)) = &mut self.editing {
                    match &key.key {
                        Key::Named(NamedKey::Enter) => { self.commit_edit(); ctx.request_redraw(); return EventResult::HANDLED; }
                        Key::Named(NamedKey::Escape) => { self.editing = None; ctx.request_redraw(); return EventResult::HANDLED; }
                        Key::Named(NamedKey::Backspace) => { buf.pop(); ctx.request_redraw(); return EventResult::HANDLED; }
                        Key::Character(s) => { if !key.modifiers.control() && !key.modifiers.super_key() { buf.push_str(s); ctx.request_redraw(); return EventResult::HANDLED; } }
                        _ => {}
                    }
                }
                match &key.key {
                    Key::Named(NamedKey::ArrowDown) => { let n = self.model.row_count(); if n>0 { let i = self.selected.map(|i| (i+1).min(n-1)).unwrap_or(0); self.selected=Some(i); if let Some(cb)=&mut self.on_select{cb(i);} ctx.request_redraw(); return EventResult::HANDLED; } }
                    Key::Named(NamedKey::ArrowUp) => { let n = self.model.row_count(); if n>0 { let i = self.selected.map(|i| i.saturating_sub(1)).unwrap_or(0); self.selected=Some(i); if let Some(cb)=&mut self.on_select{cb(i);} ctx.request_redraw(); return EventResult::HANDLED; } }
                    _ => {}
                }
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }
    fn focusable(&self) -> bool { true }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::Table; node.label = Some("Data table".into()); }
}
