//! A numeric spin box.

use etui_core::accessibility::{AccessAction, AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Point, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};
use etui_render::command::Path;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// A numeric spin box with increment/decrement controls.
pub struct SpinBox {
    min: f32,
    max: f32,
    value: f32,
    step: f32,
    enabled: bool,
    on_change: Option<Box<dyn FnMut(f32)>>,
    rect: Rect,
    dec_rect: Rect,
    inc_rect: Rect,
    focused: bool,
}

impl std::fmt::Debug for SpinBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpinBox").field("value", &self.value).finish()
    }
}

impl SpinBox {
    #[must_use]
    pub fn new(min: f32, max: f32, value: f32) -> Self {
        let (min, max) = if max >= min { (min, max) } else { (max, min) };
        Self { min, max, value: value.clamp(min, max), step: 1.0, enabled: true, on_change: None, rect: Rect::ZERO, dec_rect: Rect::ZERO, inc_rect: Rect::ZERO, focused: false }
    }
    #[must_use] pub fn step(mut self, step: f32) -> Self { self.step = step.abs().max(f32::EPSILON); self }
    #[must_use] pub fn enabled(mut self, enabled: bool) -> Self { self.enabled = enabled; self }
    #[must_use] pub fn on_change(mut self, cb: impl FnMut(f32) + 'static) -> Self { self.on_change = Some(Box::new(cb)); self }
    #[must_use] pub fn value(&self) -> f32 { self.value }
    pub fn set_value(&mut self, value: f32) { self.value = value.clamp(self.min, self.max); }

    fn emit(&mut self, v: f32) -> bool {
        let v = v.clamp(self.min, self.max);
        if (v - self.value).abs() > f32::EPSILON {
            self.value = v;
            if let Some(cb) = &mut self.on_change { cb(v); }
            true
        } else { false }
    }
    fn step_for(&self, large: bool) -> f32 { if large { self.step * 10.0 } else { self.step } }
}

impl Widget for SpinBox {
    fn widget_kind(&self) -> &'static str { "spinbox" }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
    fn transfer_state(&mut self, old: &mut dyn crate::widget::Widget) {
        if let Some(old) = old.as_any_mut().and_then(|a| a.downcast_mut::<SpinBox>()) {
            self.focused = old.focused;
            self.rect = old.rect;
            self.dec_rect = old.dec_rect;
            self.inc_rect = old.inc_rect;
        }
    }

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        constraints.constrain(Size::new(constraints.max.width.clamp(100.0, 180.0), 28.0))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) {
        self.rect = rect;
        let btn_w = 28.0f32.min(rect.width / 3.0);
        self.dec_rect = Rect::new(rect.x, rect.y, btn_w, rect.height);
        self.inc_rect = Rect::new(rect.x + rect.width - btn_w, rect.y, btn_w, rect.height);
    }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let bg = if self.enabled { ctx.theme.surface } else { ctx.theme.surface };
        ctx.painter.fill_path(&Path::rounded_rect(self.rect, 4.0), bg);
        ctx.painter.stroke_path(&Path::rounded_rect(self.rect, 4.0), 1.0, if self.focused { ctx.theme.accent } else { ctx.theme.border });
        let btn_bg = ctx.theme.surface;
        ctx.painter.fill_path(&Path::rounded_rect(self.dec_rect, 4.0), btn_bg);
        ctx.painter.fill_path(&Path::rounded_rect(self.inc_rect, 4.0), btn_bg);
        let text_color = if self.enabled { ctx.theme.text } else { ctx.theme.muted_text };
        let style = ctx.theme.text_style().with_color(text_color);
        for (label, r) in [("-", self.dec_rect), ("+", self.inc_rect)] {
            let shaped = ctx.text.shape(label, &style, None);
            let origin = Point::new(r.x + (r.width - shaped.metrics.size.width) / 2.0, r.y + (r.height - shaped.metrics.size.height) / 2.0);
            for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
        }
        let text = if self.step.fract().abs() < f32::EPSILON { format!("{}", self.value as i64) } else { format!("{:.2}", self.value) };
        let shaped = ctx.text.shape(&text, &style, None);
        let mid = Rect::new(self.dec_rect.x + self.dec_rect.width, self.rect.y, (self.inc_rect.x - (self.dec_rect.x + self.dec_rect.width)).max(0.0), self.rect.height);
        let origin = Point::new(mid.x + (mid.width - shaped.metrics.size.width) / 2.0, mid.y + (mid.height - shaped.metrics.size.height) / 2.0);
        for run in shaped.runs() { ctx.painter.draw_text(origin, run); }
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        if !self.enabled { return EventResult::IGNORED; }
        match event {
            Event::Pointer(pointer) => match pointer.kind {
                PointerKind::Down if pointer.button == Some(PointerButton::Primary) => {
                    if self.dec_rect.contains(pointer.position) {
                        self.emit(self.value - self.step_for(pointer.modifiers.shift()));
                        ctx.request_focus(ctx.target); ctx.request_redraw(); return EventResult::HANDLED;
                    }
                    if self.inc_rect.contains(pointer.position) {
                        self.emit(self.value + self.step_for(pointer.modifiers.shift()));
                        ctx.request_focus(ctx.target); ctx.request_redraw(); return EventResult::HANDLED;
                    }
                    if self.rect.contains(pointer.position) { ctx.request_focus(ctx.target); return EventResult::HANDLED; }
                    EventResult::IGNORED
                }
                _ => EventResult::IGNORED,
            },
            Event::Keyboard(key) if self.focused && key.is_pressed() => {
                let step = self.step_for(key.modifiers.shift());
                let next = match &key.key {
                    Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::PageDown) => Some(self.value - step),
                    Key::Named(NamedKey::ArrowUp) | Key::Named(NamedKey::PageUp) => Some(self.value + step),
                    Key::Named(NamedKey::Home) => Some(self.min),
                    Key::Named(NamedKey::End) => Some(self.max),
                    _ => None,
                };
                if let Some(v) = next { self.emit(v); ctx.request_redraw(); EventResult::HANDLED } else { EventResult::IGNORED }
            }
            _ => EventResult::IGNORED,
        }
    }
    fn focusable(&self) -> bool { self.enabled }
    fn focus_changed(&mut self, focused: bool) { self.focused = focused; }
    fn access_action(&mut self, _ctx: &mut EventCtx<'_>, action: &AccessAction) -> EventResult {
        match action {
            AccessAction::Increment => { self.emit(self.value + self.step); EventResult::HANDLED }
            AccessAction::Decrement => { self.emit(self.value - self.step); EventResult::HANDLED }
            _ => EventResult::IGNORED,
        }
    }
    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::Slider;
        node.label = Some("SpinBox".into());
        node.value = Some(self.value.to_string());
        node.disabled = !self.enabled;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spinbox_clamps() {
        let mut s = SpinBox::new(0.0, 5.0, 10.0);
        assert_eq!(s.value(), 5.0);
        s.set_value(-1.0);
        assert_eq!(s.value(), 0.0);
    }
}
