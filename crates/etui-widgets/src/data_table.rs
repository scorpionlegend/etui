//! A simple data-driven table with sorting, filtering, paging and selection.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};
use etui_render::command::Path;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    Text(String),
    Number(f64),
    Bool(bool),
}
impl CellValue {
    #[must_use] pub fn as_text(&self) -> String {
        match self { Self::Text(s)=>s.clone(), Self::Number(n)=>{ if n.fract()==0.0 { format!("{}", *n as i64) } else { n.to_string() } }, Self::Bool(b)=>b.to_string() }
    }
}
impl From<&str> for CellValue { fn from(v:&str)->Self{Self::Text(v.to_owned())} }
impl From<String> for CellValue { fn from(v:String)->Self{Self::Text(v)} }
impl From<f64> for CellValue { fn from(v:f64)->Self{Self::Number(v)} }
impl From<bool> for CellValue { fn from(v:bool)->Self{Self::Bool(v)} }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnKind { Text, Number, Bool }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableColumn { pub header: String, pub kind: ColumnKind }
impl TableColumn {
    #[must_use] pub fn text(header: impl Into<String>) -> Self { Self { header: header.into(), kind: ColumnKind::Text } }
    #[must_use] pub fn number(header: impl Into<String>) -> Self { Self { header: header.into(), kind: ColumnKind::Number } }
    #[must_use] pub fn bool(header: impl Into<String>) -> Self { Self { header: header.into(), kind: ColumnKind::Bool } }
}

pub trait TableModel {
    fn column_count(&self) -> usize;
    fn row_count(&self) -> usize;
    fn header(&self, col: usize) -> String;
    fn cell_value(&self, row: usize, col: usize) -> CellValue { CellValue::Text(self.cell(row, col)) }
    fn cell(&self, row: usize, col: usize) -> String { self.cell_value(row,col).as_text() }
    fn column_kind(&self, _col: usize) -> ColumnKind { ColumnKind::Text }
    fn set_cell(&mut self, _row: usize, _col: usize, _value: String) -> bool { false }
    fn sort_by(&mut self, col: usize, ascending: bool) {
        let _ = (col, ascending);
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VecTableModel {
    pub columns: Vec<TableColumn>,
    pub rows: Vec<Vec<CellValue>>,
}

impl VecTableModel {
    #[must_use]
    pub fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self {
        Self {
            columns: headers.into_iter().map(TableColumn::text).collect(),
            rows: rows.into_iter().map(|r| r.into_iter().map(CellValue::Text).collect()).collect(),
        }
    }
    #[must_use]
    pub fn typed(columns: Vec<TableColumn>, rows: Vec<Vec<CellValue>>) -> Self { Self { columns, rows } }
}

impl TableModel for VecTableModel {
    fn column_count(&self) -> usize { self.columns.len() }
    fn row_count(&self) -> usize { self.rows.len() }
    fn header(&self, col: usize) -> String { self.columns.get(col).map(|c| c.header.clone()).unwrap_or_default() }
    fn column_kind(&self, col: usize) -> ColumnKind { self.columns.get(col).map(|c| c.kind.clone()).unwrap_or(ColumnKind::Text) }
    fn cell_value(&self, row: usize, col: usize) -> CellValue { self.rows.get(row).and_then(|r| r.get(col)).cloned().unwrap_or(CellValue::Text(String::new())) }
    fn set_cell(&mut self, row: usize, col: usize, value: String) -> bool {
        let kind = self.column_kind(col);
        if let Some(r) = self.rows.get_mut(row) {
            if col >= r.len() { r.resize(col + 1, CellValue::Text(String::new())); }
            r[col] = match kind {
                ColumnKind::Number => value.parse::<f64>().map(CellValue::Number).unwrap_or(CellValue::Text(value)),
                ColumnKind::Bool => CellValue::Bool(matches!(value.to_ascii_lowercase().as_str(), "true"|"1"|"yes")),
                ColumnKind::Text => CellValue::Text(value),
            };
            true
        } else { false }
    }
    fn sort_by(&mut self, col: usize, ascending: bool) {
        self.rows.sort_by(|a,b| {
            let av = a.get(col).cloned().unwrap_or(CellValue::Text(String::new()));
            let bv = b.get(col).cloned().unwrap_or(CellValue::Text(String::new()));
            let ord = match (av,bv) {
                (CellValue::Number(a), CellValue::Number(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
                (CellValue::Bool(a), CellValue::Bool(b)) => a.cmp(&b),
                (a,b) => a.as_text().to_ascii_lowercase().cmp(&b.as_text().to_ascii_lowercase()),
            };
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
    sort: Vec<SortState>, // multi-sort stack (last click primary)
    filter: String,
    page: usize,
    page_size: usize,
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
        Self { model, selected: None, sort: Vec::new(), filter: String::new(), page: 0, page_size: 0, on_select: None, on_edit: None, editing: None, row_height: 28.0, header_height: 30.0, rect: Rect::ZERO }
    }
    #[must_use] pub fn selected(mut self, row: usize) -> Self { self.selected = Some(row); self }
    #[must_use] pub fn filter(mut self, filter: impl Into<String>) -> Self { self.filter = filter.into(); self.page=0; self }
    #[must_use] pub fn page_size(mut self, size: usize) -> Self { self.page_size = size; self }
    #[must_use] pub fn on_select(mut self, cb: impl FnMut(usize) + 'static) -> Self { self.on_select = Some(Box::new(cb)); self }
    #[must_use] pub fn on_edit(mut self, cb: impl FnMut(usize, usize, String) + 'static) -> Self { self.on_edit = Some(Box::new(cb)); self }
    pub fn model(&self) -> &dyn TableModel { &*self.model }
    pub fn model_mut(&mut self) -> &mut dyn TableModel { &mut *self.model }
    pub fn set_model(&mut self, model: Box<dyn TableModel>) { self.model = model; self.selected = None; self.editing = None; self.page = 0; }
    pub fn set_filter(&mut self, filter: impl Into<String>) { self.filter = filter.into(); self.page = 0; }
    pub fn set_page(&mut self, page: usize) { self.page = page; }
    #[must_use] pub fn page(&self) -> usize { self.page }

    fn filtered_rows(&self) -> Vec<usize> {
        let filter = self.filter.trim().to_ascii_lowercase();
        let mut rows: Vec<usize> = (0..self.model.row_count()).filter(|&r| {
            if filter.is_empty() { return true; }
            (0..self.model.column_count()).any(|c| self.model.cell(r,c).to_ascii_lowercase().contains(&filter))
        }).collect();
        // multi-sort: apply in reverse order of stack so last is primary
        for s in self.sort.iter().rev() {
            let col = s.column; let asc = s.ascending;
            rows.sort_by(|&a,&b| {
                let av = self.model.cell_value(a,col); let bv = self.model.cell_value(b,col);
                let ord = match (av,bv) {
                    (CellValue::Number(a), CellValue::Number(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
                    (CellValue::Bool(a), CellValue::Bool(b)) => a.cmp(&b),
                    (a,b) => a.as_text().to_ascii_lowercase().cmp(&b.as_text().to_ascii_lowercase()),
                };
                if asc { ord } else { ord.reverse() }
            });
        }
        rows
    }
    fn visible_rows(&self) -> Vec<usize> {
        let rows = self.filtered_rows();
        if self.page_size == 0 { return rows; }
        let start = self.page.saturating_mul(self.page_size);
        rows.into_iter().skip(start).take(self.page_size).collect()
    }
    fn col_width(&self, total: f32) -> f32 { let cols = self.model.column_count().max(1); (total / cols as f32).max(40.0) }
    fn row_at(&self, y: f32) -> Option<usize> {
        let y = y - self.rect.y - self.header_height; if y < 0.0 { return None; }
        let idx = (y / self.row_height) as usize; let vis = self.visible_rows(); vis.get(idx).copied()
    }
    fn col_at(&self, x: f32) -> Option<usize> {
        let x = x - self.rect.x; if x < 0.0 { return None; }
        let idx = (x / self.col_width(self.rect.width)) as usize; if idx < self.model.column_count() { Some(idx) } else { None }
    }
    fn toggle_sort(&mut self, col: usize, multi: bool) {
        if !multi { self.sort.retain(|s| s.column == col); }
        if let Some(pos) = self.sort.iter().position(|s| s.column == col) {
            let asc = !self.sort[pos].ascending;
            self.sort[pos].ascending = asc;
        } else {
            self.sort.push(SortState { column: col, ascending: true });
        }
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
        let visible = self.visible_rows().len();
        let h = self.header_height + visible as f32 * self.row_height;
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
            if let Some(s) = self.sort.iter().find(|s| s.column == c) { label.push_str(if s.ascending { " ▲" } else { " ▼" }); }
            let style = ctx.theme.text_style();
            let shaped = ctx.text.shape(&label, &style, None);
            let origin = etui_core::geometry::Point::new(x + 8.0, r.y + (self.header_height - shaped.metrics.size.height)/2.0);
            for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
        }
        let visible = self.visible_rows();
        for (vi, row_idx) in visible.into_iter().enumerate() {
            let y = r.y + self.header_height + vi as f32 * self.row_height;
            if Some(row_idx) == self.selected { ctx.painter.fill_rect(Rect::new(r.x, y, r.width, self.row_height), ctx.theme.accent.with_alpha(35)); }
            for c in 0..cols {
                let x = r.x + c as f32 * cw;
                let text = if let Some((er,ec,val)) = &self.editing { if *er==row_idx && *ec==c { val.clone() } else { self.model.cell(row_idx,c) } } else { self.model.cell(row_idx,c) };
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
                        if let Some(col) = self.col_at(pointer.position.x) { self.toggle_sort(col, pointer.modifiers.shift()); ctx.request_redraw(); return EventResult::HANDLED; }
                    }
                    if let Some(row) = self.row_at(pointer.position.y) {
                        if self.selected == Some(row) {
                            if let Some(col) = self.col_at(pointer.position.x) { self.editing = Some((row, col, self.model.cell(row,col))); }
                        } else {
                            self.commit_edit(); self.selected = Some(row); if let Some(cb) = &mut self.on_select { cb(row); }
                        }
                        ctx.request_focus(ctx.target); ctx.request_redraw(); return EventResult::HANDLED;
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
                    Key::Named(NamedKey::ArrowDown) => { let vis=self.visible_rows(); if let Some(pos)=vis.iter().position(|r| Some(*r)==self.selected).map(|p| (p+1).min(vis.len()-1)).or(Some(0)) { if let Some(&row)=vis.get(pos) { self.selected=Some(row); if let Some(cb)=&mut self.on_select{cb(row);} ctx.request_redraw(); return EventResult::HANDLED; } } }
                    Key::Named(NamedKey::ArrowUp) => { let vis=self.visible_rows(); if let Some(pos)=vis.iter().position(|r| Some(*r)==self.selected).map(|p| p.saturating_sub(1)).or(Some(0)) { if let Some(&row)=vis.get(pos) { self.selected=Some(row); if let Some(cb)=&mut self.on_select{cb(row);} ctx.request_redraw(); return EventResult::HANDLED; } } }
                    Key::Named(NamedKey::PageDown) => { if self.page_size>0 { self.page += 1; ctx.request_redraw(); return EventResult::HANDLED; } }
                    Key::Named(NamedKey::PageUp) => { if self.page_size>0 { self.page = self.page.saturating_sub(1); ctx.request_redraw(); return EventResult::HANDLED; } }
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
