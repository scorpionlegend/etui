//! A horizontal slider.

use etui_core::accessibility::{AccessAction, AccessNode, Role};
use etui_core::event::{Event, EventResult, PointerButton, PointerKind};
use etui_core::geometry::{Constraints, Rect, Size};
use etui_core::keyboard::{Key, NamedKey};
use etui_render::command::Path;

use crate::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use crate::node::WidgetNode;
use crate::widget::Widget;

/// A horizontal value slider.
pub struct Slider {
    min: f32,
    max: f32,
    value: f32,
    step: Option<f32>,
    enabled: bool,
    on_change: Option<Box<dyn FnMut(f32)>>,
    rect: Rect,
    dragging: bool,
    hovered: bool,
    focused: bool,
}

impl std::fmt::Debug for Slider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slider").field("min", &self.min).field("max", &self.max).field("value", &self.value).finish()
    }
}

impl Slider {
    #[must_use]
    pub fn new(min: f32, max: f32, value: f32) -> Self {
        let (min, max) = if max >= min { (min, max) } else { (max, min) };
        Self { min, max, value: value.clamp(min, max), step: None, enabled: true, on_change: None, rect: Rect::ZERO, dragging: false, hovered: false, focused: false }
    }
    #[must_use] pub fn step(mut self, step: f32) -> Self { self.step = Some(step.abs()); self }
    #[must_use] pub fn enabled(mut self, enabled: bool) -> Self { self.enabled = enabled; self }
    #[must_use] pub fn on_change(mut self, cb: impl FnMut(f32) + 'static) -> Self { self.on_change = Some(Box::new(cb)); self }
    #[must_use] pub fn value(&self) -> f32 { self.value }
    pub fn set_value(&mut self, value: f32) { self.value = self.snap(value.clamp(self.min, self.max)); }

    fn snap(&self, v: f32) -> f32 {
        if let Some(step) = self.step.filter(|s| *s > 0.0) {
            let n = ((v - self.min) / step).round();
            (self.min + n * step).clamp(self.min, self.max)
        } else { v }
    }
    fn ratio(&self) -> f32 {
        let range = self.max - self.min;
        if range <= 0.0 { 0.0 } else { ((self.value - self.min) / range).clamp(0.0, 1.0) }
    }
    fn value_from_x(&self, x: f32) -> f32 {
        let pad = 8.0;
        let left = self.rect.x + pad;
        let w = (self.rect.width - pad * 2.0).max(1.0);
        let t = ((x - left) / w).clamp(0.0, 1.0);
        self.snap(self.min + t * (self.max - self.min))
    }
    fn emit(&mut self, v: f32) -> bool {
        let v = self.snap(v.clamp(self.min, self.max));
        if (v - self.value).abs() > f32::EPSILON {
            self.value = v;
            if let Some(cb) = &mut self.on_change { cb(v); }
            true
        } else { false }
    }
}

impl Widget for Slider {
    fn widget_kind(&self) -> &'static str { "slider" }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
    fn transfer_state(&mut self, old: &mut dyn crate::widget::Widget) {
        if let Some(old) = old.as_any_mut().and_then(|a| a.downcast_mut::<Slider>()) {
            self.dragging = old.dragging;
            self.hovered = old.hovered;
            self.focused = old.focused;
            self.rect = old.rect;
        }
    }

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _children: &mut [WidgetNode], constraints: Constraints) -> Size {
        constraints.constrain(Size::new(constraints.max.width.clamp(120.0, 260.0), 24.0))
    }
    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _children: &mut [WidgetNode], rect: Rect) { self.rect = rect; }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {
        let r = self.rect;
        let cy = r.y + r.height / 2.0;
        let track = Rect::new(r.x + 8.0, cy - 2.0, (r.width - 16.0).max(1.0), 4.0);
        ctx.painter.fill_path(&Path::rounded_rect(track, 2.0), ctx.theme.border);
        let fill = Rect::new(track.x, track.y, track.width * self.ratio(), track.height);
        if fill.width > 0.0 { ctx.painter.fill_path(&Path::rounded_rect(fill, 2.0), ctx.theme.accent); }
        let knob_x = track.x + track.width * self.ratio();
        let knob = Rect::new(knob_x - 7.0, cy - 7.0, 14.0, 14.0);
        let color = if !self.enabled { ctx.theme.muted_text } else if self.dragging || self.hovered || self.focused { ctx.theme.accent } else { ctx.theme.accent };
        ctx.painter.fill_path(&Path::rounded_rect(knob, 7.0), color);
    }
    fn event(&mut self, ctx: &mut EventCtx<'_>, _children: &mut [WidgetNode], event: &Event) -> EventResult {
        if !self.enabled { return EventResult::IGNORED; }
        match event {
            Event::Pointer(pointer) => match pointer.kind {
                PointerKind::Down if pointer.button == Some(PointerButton::Primary) && self.rect.contains(pointer.position) => {
                    self.dragging = true;
                    self.emit(self.value_from_x(pointer.position.x));
                    ctx.request_focus(ctx.target);
                    ctx.capture_pointer();
                    ctx.request_redraw();
                    EventResult::HANDLED
                }
                PointerKind::Move => {
                    let hovered = self.rect.contains(pointer.position);
                    let mut changed = hovered != self.hovered;
                    self.hovered = hovered;
                    if self.dragging { changed = self.emit(self.value_from_x(pointer.position.x)) || changed; }
                    if changed { ctx.request_redraw(); EventResult::HANDLED } else { EventResult::IGNORED }
                }
                PointerKind::Up if pointer.button == Some(PointerButton::Primary) && self.dragging => {
                    self.dragging = false;
                    self.emit(self.value_from_x(pointer.position.x));
                    ctx.release_pointer();
                    ctx.request_redraw();
                    EventResult::HANDLED
                }
                PointerKind::Leave => {
                    if self.hovered { self.hovered = false; ctx.request_redraw(); }
                    EventResult::IGNORED
                }
                _ => EventResult::IGNORED,
            },
            Event::Keyboard(key) if self.focused && key.is_pressed() => {
                let step = self.step.unwrap_or(((self.max - self.min) / 20.0).max(0.01));
                let next = match &key.key {
                    Key::Named(NamedKey::ArrowLeft) | Key::Named(NamedKey::ArrowDown) => Some(self.value - step),
                    Key::Named(NamedKey::ArrowRight) | Key::Named(NamedKey::ArrowUp) => Some(self.value + step),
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
        let step = self.step.unwrap_or(((self.max - self.min) / 20.0).max(0.01));
        match action {
            AccessAction::Increment => { self.emit(self.value + step); EventResult::HANDLED }
            AccessAction::Decrement => { self.emit(self.value - step); EventResult::HANDLED }
            _ => EventResult::IGNORED,
        }
    }
    fn accessibility(&self, node: &mut AccessNode) {
        node.role = Role::Slider;
        node.value = Some(format!("{:.2}", self.value));
        node.disabled = !self.enabled;
        node.label = Some("Slider".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slider_clamps_and_snaps() {
        let mut s = Slider::new(0.0, 10.0, 99.0).step(1.0);
        assert_eq!(s.value(), 10.0);
        s.set_value(-5.0);
        assert_eq!(s.value(), 0.0);
        s.set_value(3.3);
        assert_eq!(s.value(), 3.0);
    }
}
