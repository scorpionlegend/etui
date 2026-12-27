//! Common dialog flow widgets.

use etui_core::accessibility::{AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_render::command::Path;

use crate::button::Button;
use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::label::Label;
use crate::node::WidgetNode;
use crate::text_input::TextInput;
use crate::widget::Widget;

pub struct AlertDialog {
    title: String,
    message: String,
    open: bool,
    on_close: Option<Box<dyn FnMut()>>,
    ok_rect: Rect,
}

impl std::fmt::Debug for AlertDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("AlertDialog").field("title",&self.title).field("open",&self.open).finish() }
}

impl AlertDialog {
    #[must_use] pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self { title: title.into(), message: message.into(), open: true, on_close: None, ok_rect: Rect::ZERO }
    }
    #[must_use] pub fn open(mut self, open: bool) -> Self { self.open = open; self }
    #[must_use] pub fn on_close(mut self, cb: impl FnMut() + 'static) -> Self { self.on_close = Some(Box::new(cb)); self }
    pub fn set_open(&mut self, open: bool) { self.open = open; }
}

impl Widget for AlertDialog {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let w = 360.0f32.min(constraints.max.width);
        let style = ctx.theme.text_style();
        let m = ctx.text.measure(&self.message, &style, Some(w-32.0));
        constraints.constrain(Size::new(w, 120.0 + m.size.height))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) {
        self.ok_rect = Rect::new(rect.x + rect.width - 96.0, rect.y + rect.height - 44.0, 72.0, 28.0);
    }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        if !self.open { return; }
        let r = ctx.rect;
        ctx.painter.fill_path(&Path::rounded_rect(r, 8.0), ctx.theme.surface);
        ctx.painter.stroke_path(&Path::rounded_rect(r, 8.0), 1.0, ctx.theme.border);
        let title = ctx.text.shape(&self.title, &ctx.theme.text_style(), None);
        for run in title.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(r.x+16.0, r.y+16.0), run); }
        let msg = ctx.text.shape(&self.message, &ctx.theme.muted_text_style(), Some(r.width-32.0));
        for run in msg.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(r.x+16.0, r.y+48.0), run); }
        ctx.painter.fill_path(&Path::rounded_rect(self.ok_rect, 6.0), ctx.theme.accent);
        let ok = ctx.text.shape("OK", &ctx.theme.text_style().with_color(ctx.theme.accent_text), None);
        for run in ok.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(self.ok_rect.x+24.0, self.ok_rect.y+6.0), run); }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        if !self.open { return EventResult::IGNORED; }
        if let Event::Pointer(p) = event {
            if p.kind == PointerKind::Down && p.button == Some(PointerButton::Primary) && self.ok_rect.contains(p.position) {
                self.open = false;
                if let Some(cb) = &mut self.on_close { cb(); }
                ctx.request_redraw();
                return EventResult::HANDLED;
            }
        }
        EventResult::IGNORED
    }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::Dialog; node.label = Some(self.title.clone()); }
}

pub struct ConfirmDialog {
    title: String,
    message: String,
    confirm_label: String,
    cancel_label: String,
    open: bool,
    on_confirm: Option<Box<dyn FnMut()>>,
    on_cancel: Option<Box<dyn FnMut()>>,
    ok_rect: Rect,
    cancel_rect: Rect,
}

impl std::fmt::Debug for ConfirmDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("ConfirmDialog").field("title",&self.title).field("open",&self.open).finish() }
}

impl ConfirmDialog {
    #[must_use] pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self { title: title.into(), message: message.into(), confirm_label: "OK".into(), cancel_label: "Cancel".into(), open: true, on_confirm: None, on_cancel: None, ok_rect: Rect::ZERO, cancel_rect: Rect::ZERO }
    }
    #[must_use] pub fn labels(mut self, confirm: impl Into<String>, cancel: impl Into<String>) -> Self { self.confirm_label = confirm.into(); self.cancel_label = cancel.into(); self }
    #[must_use] pub fn open(mut self, open: bool) -> Self { self.open = open; self }
    #[must_use] pub fn on_confirm(mut self, cb: impl FnMut() + 'static) -> Self { self.on_confirm = Some(Box::new(cb)); self }
    #[must_use] pub fn on_cancel(mut self, cb: impl FnMut() + 'static) -> Self { self.on_cancel = Some(Box::new(cb)); self }
    pub fn set_open(&mut self, open: bool) { self.open = open; }
}

impl Widget for ConfirmDialog {
    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let w = 380.0f32.min(constraints.max.width);
        let m = ctx.text.measure(&self.message, &ctx.theme.text_style(), Some(w-32.0));
        constraints.constrain(Size::new(w, 120.0 + m.size.height))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) {
        self.ok_rect = Rect::new(rect.x + rect.width - 96.0, rect.y + rect.height - 44.0, 80.0, 28.0);
        self.cancel_rect = Rect::new(rect.x + rect.width - 184.0, rect.y + rect.height - 44.0, 80.0, 28.0);
    }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        if !self.open { return; }
        let r = ctx.rect;
        ctx.painter.fill_path(&Path::rounded_rect(r, 8.0), ctx.theme.surface);
        ctx.painter.stroke_path(&Path::rounded_rect(r, 8.0), 1.0, ctx.theme.border);
        let title = ctx.text.shape(&self.title, &ctx.theme.text_style(), None);
        for run in title.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(r.x+16.0, r.y+16.0), run); }
        let msg = ctx.text.shape(&self.message, &ctx.theme.muted_text_style(), Some(r.width-32.0));
        for run in msg.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(r.x+16.0, r.y+48.0), run); }
        ctx.painter.fill_path(&Path::rounded_rect(self.cancel_rect, 6.0), ctx.theme.background);
        ctx.painter.stroke_path(&Path::rounded_rect(self.cancel_rect, 6.0), 1.0, ctx.theme.border);
        let cancel = ctx.text.shape(&self.cancel_label, &ctx.theme.text_style(), None);
        for run in cancel.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(self.cancel_rect.x+12.0, self.cancel_rect.y+6.0), run); }
        ctx.painter.fill_path(&Path::rounded_rect(self.ok_rect, 6.0), ctx.theme.accent);
        let ok = ctx.text.shape(&self.confirm_label, &ctx.theme.text_style().with_color(ctx.theme.accent_text), None);
        for run in ok.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(self.ok_rect.x+12.0, self.ok_rect.y+6.0), run); }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        if !self.open { return EventResult::IGNORED; }
        if let Event::Pointer(p) = event {
            if p.kind == PointerKind::Down && p.button == Some(PointerButton::Primary) {
                if self.ok_rect.contains(p.position) { self.open=false; if let Some(cb)=&mut self.on_confirm { cb(); } ctx.request_redraw(); return EventResult::HANDLED; }
                if self.cancel_rect.contains(p.position) { self.open=false; if let Some(cb)=&mut self.on_cancel { cb(); } ctx.request_redraw(); return EventResult::HANDLED; }
            }
        }
        EventResult::IGNORED
    }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::Dialog; node.label = Some(self.title.clone()); }
}

/// Stateful file picker field (path display + Browse button). App wires browse action.
pub struct FilePickerField {
    path: String,
    browse_label: String,
    on_browse: Option<Box<dyn FnMut()>>,
    browse_rect: Rect,
}

impl std::fmt::Debug for FilePickerField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("FilePickerField").field("path",&self.path).finish() }
}

impl FilePickerField {
    #[must_use] pub fn new(path: impl Into<String>) -> Self { Self { path: path.into(), browse_label: "Browse...".into(), on_browse: None, browse_rect: Rect::ZERO } }
    #[must_use] pub fn browse_label(mut self, label: impl Into<String>) -> Self { self.browse_label = label.into(); self }
    #[must_use] pub fn on_browse(mut self, cb: impl FnMut() + 'static) -> Self { self.on_browse = Some(Box::new(cb)); self }
    pub fn set_path(&mut self, path: impl Into<String>) { self.path = path.into(); }
    #[must_use] pub fn path(&self) -> &str { &self.path }
}

impl Widget for FilePickerField {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        constraints.constrain(Size::new(constraints.max.width.max(220.0), 32.0))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) {
        self.browse_rect = Rect::new(rect.x + rect.width - 96.0, rect.y, 96.0, rect.height);
    }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let r = ctx.rect;
        let input = Rect::new(r.x, r.y, (r.width - 104.0).max(40.0), r.height);
        ctx.painter.fill_path(&Path::rounded_rect(input, 4.0), ctx.theme.surface);
        ctx.painter.stroke_path(&Path::rounded_rect(input, 4.0), 1.0, ctx.theme.border);
        let txt = ctx.text.shape(&self.path, &ctx.theme.text_style(), None);
        for run in txt.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(input.x+8.0, input.y+7.0), run); }
        ctx.painter.fill_path(&Path::rounded_rect(self.browse_rect, 4.0), ctx.theme.background);
        ctx.painter.stroke_path(&Path::rounded_rect(self.browse_rect, 4.0), 1.0, ctx.theme.border);
        let b = ctx.text.shape(&self.browse_label, &ctx.theme.text_style(), None);
        for run in b.runs() { ctx.painter.draw_text(etui_core::geometry::Point::new(self.browse_rect.x+12.0, self.browse_rect.y+7.0), run); }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        if let Event::Pointer(p) = event {
            if p.kind == PointerKind::Down && p.button == Some(PointerButton::Primary) && self.browse_rect.contains(p.position) {
                if let Some(cb) = &mut self.on_browse { cb(); }
                ctx.request_redraw();
                return EventResult::HANDLED;
            }
        }
        EventResult::IGNORED
    }
    fn accessibility(&self, node: &mut AccessNode) { node.role = Role::TextInput; node.label = Some("File path".into()); node.value = Some(self.path.clone()); }
}
