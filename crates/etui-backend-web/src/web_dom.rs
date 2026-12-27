//! Browser DOM/canvas event-loop binding (wasm).

#[cfg(feature = "web-dom")]
use wasm_bindgen::JsCast;
#[cfg(feature = "web-dom")]
use wasm_bindgen::prelude::*;
#[cfg(feature = "web-dom")]
use std::cell::RefCell;
#[cfg(feature = "web-dom")]
use std::rc::Rc;

#[cfg(feature = "web-dom")]
use etui_core::event::{Event, PointerButton, PointerEvent, PointerKind};
#[cfg(feature = "web-dom")]
use etui_core::geometry::Point;

/// Mounts a canvas for rendering RGBA frames (basic binding).
#[cfg(feature = "web-dom")]
pub fn paint_rgba_to_canvas(canvas_id: &str, pixels: &[u8], width: u32, height: u32) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas: web_sys::HtmlCanvasElement = doc
        .get_element_by_id(canvas_id)
        .ok_or_else(|| JsValue::from_str("canvas not found"))?
        .dyn_into()?;
    canvas.set_width(width);
    canvas.set_height(height);
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("2d context missing"))?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()?;
    let mut rgba = pixels.to_vec();
    let image = web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(&mut rgba[..]), width, height)?;
    ctx.put_image_data(&image, 0.0, 0.0)?;
    Ok(())
}

#[cfg(feature = "web-dom")]
pub fn pointer_event_from_mouse(e: &web_sys::MouseEvent, kind: PointerKind) -> Event {
    let mut p = PointerEvent::new(Point::new(e.offset_x() as f32, e.offset_y() as f32), kind);
    p.button = match e.button() {
        0 => Some(PointerButton::Primary),
        1 => Some(PointerButton::Middle),
        2 => Some(PointerButton::Secondary),
        _ => None,
    };
    Event::Pointer(p)
}

#[cfg(feature = "web-dom")]
type DomClosure = Closure<dyn FnMut(web_sys::Event)>;

#[cfg(feature = "web-dom")]
pub struct DomListeners {
    target: web_sys::EventTarget,
    entries: Vec<(String, DomClosure)>,
}

#[cfg(feature = "web-dom")]
impl DomListeners {
    pub fn detach(mut self) -> Result<(), JsValue> {
        for (name, cb) in self.entries.drain(..) {
            self.target.remove_event_listener_with_callback(&name, cb.as_ref().unchecked_ref())?;
        }
        Ok(())
    }
}

#[cfg(feature = "web-dom")]
impl Drop for DomListeners {
    fn drop(&mut self) {
        for (name, cb) in self.entries.drain(..) {
            let _ = self.target.remove_event_listener_with_callback(&name, cb.as_ref().unchecked_ref());
        }
    }
}

/// Attaches basic mouse listeners to a canvas and forwards ETUI events.
#[cfg(feature = "web-dom")]
pub fn attach_canvas_pointer_listeners(
    canvas_id: &str,
    sink: Rc<RefCell<dyn FnMut(Event)>>,
) -> Result<DomListeners, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas: web_sys::HtmlCanvasElement = doc
        .get_element_by_id(canvas_id)
        .ok_or_else(|| JsValue::from_str("canvas not found"))?
        .dyn_into()?;
    let target: web_sys::EventTarget = canvas.clone().into();
    let mut entries: Vec<(String, DomClosure)> = Vec::new();

    let mut add = |name: &str, kind: PointerKind| -> Result<(), JsValue> {
        let sink = sink.clone();
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            if let Ok(me) = e.dyn_into::<web_sys::MouseEvent>() {
                (sink.borrow_mut())(pointer_event_from_mouse(&me, kind));
            }
        });
        target.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())?;
        entries.push((name.to_string(), cb));
        Ok(())
    };

    add("mousedown", PointerKind::Down)?;
    add("mousemove", PointerKind::Move)?;
    add("mouseup", PointerKind::Up)?;
    add("mouseleave", PointerKind::Leave)?;

    Ok(DomListeners { target, entries })
}

#[cfg(feature = "web-dom")]
pub struct RafLoop {
    running: Rc<RefCell<bool>>,
}

#[cfg(feature = "web-dom")]
impl RafLoop {
    pub fn stop(&self) { *self.running.borrow_mut() = false; }
}

/// Starts a requestAnimationFrame loop. Callback receives timestamp (ms).
#[cfg(feature = "web-dom")]
pub fn start_raf_loop(mut tick: impl FnMut(f64) + 'static) -> Result<RafLoop, JsValue> {
    let running = Rc::new(RefCell::new(true));
    let running_cb = running.clone();
    let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let g = f.clone();
    *g.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
        if !*running_cb.borrow() { return; }
        tick(ts);
        if *running_cb.borrow() {
            if let Some(win) = web_sys::window() {
                let _ = win.request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref());
            }
        }
    }));
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    window.request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
    Ok(RafLoop { running })
}
// --- keyboard / wheel / touch mapping (web-dom) ---

#[cfg(feature = "web-dom")]
use etui_core::event::{WheelEvent, WheelUnit};
#[cfg(feature = "web-dom")]
use etui_core::keyboard::{Key, KeyEvent, KeyState, Modifiers, NamedKey};

#[cfg(feature = "web-dom")]
fn dom_modifiers_keyboard(e: &web_sys::KeyboardEvent) -> Modifiers {
    let mut m = Modifiers::NONE;
    if e.shift_key() { m = m.union(Modifiers::SHIFT); }
    if e.ctrl_key() { m = m.union(Modifiers::CONTROL); }
    if e.alt_key() { m = m.union(Modifiers::ALT); }
    if e.meta_key() { m = m.union(Modifiers::SUPER); }
    m
}

#[cfg(feature = "web-dom")]
fn dom_named_key(key: &str) -> Option<NamedKey> {
    Some(match key {
        "Enter" => NamedKey::Enter,
        "Tab" => NamedKey::Tab,
        "Backspace" => NamedKey::Backspace,
        "Delete" => NamedKey::Delete,
        "Escape" => NamedKey::Escape,
        "ArrowLeft" => NamedKey::ArrowLeft,
        "ArrowRight" => NamedKey::ArrowRight,
        "ArrowUp" => NamedKey::ArrowUp,
        "ArrowDown" => NamedKey::ArrowDown,
        "Home" => NamedKey::Home,
        "End" => NamedKey::End,
        "PageUp" => NamedKey::PageUp,
        "PageDown" => NamedKey::PageDown,
        " " | "Spacebar" => NamedKey::Space,
        _ => return None,
    })
}

#[cfg(feature = "web-dom")]
pub fn keyboard_event_from_dom(e: &web_sys::KeyboardEvent, pressed: bool) -> Event {
    let key_str = e.key();
    let key = if let Some(named) = dom_named_key(&key_str) {
        Key::Named(named)
    } else {
        Key::Character(key_str)
    };
    let mut ke = KeyEvent::new(key, if pressed { KeyState::Pressed } else { KeyState::Released }, dom_modifiers_keyboard(e));
    ke.repeat = e.repeat();
    Event::Keyboard(ke)
}

#[cfg(feature = "web-dom")]
pub fn wheel_event_from_dom(e: &web_sys::WheelEvent) -> Event {
    let unit = match e.delta_mode() {
        1 => WheelUnit::Line,
        2 => WheelUnit::Page,
        _ => WheelUnit::Pixel,
    };
    Event::Wheel(WheelEvent {
        position: Point::new(e.offset_x() as f32, e.offset_y() as f32),
        delta: Point::new(e.delta_x() as f32, e.delta_y() as f32),
        unit,
        modifiers: Modifiers::NONE,
    })
}

#[cfg(feature = "web-dom")]
pub fn pointer_event_from_dom_pointer(e: &web_sys::PointerEvent, kind: PointerKind) -> Event {
    let mut p = PointerEvent::new(Point::new(e.offset_x() as f32, e.offset_y() as f32), kind);
    p.button = match e.button() {
        0 => Some(PointerButton::Primary),
        1 => Some(PointerButton::Middle),
        2 => Some(PointerButton::Secondary),
        _ => None,
    };
    p.pointer_id = e.pointer_id() as u64;
    p.pressure = e.pressure() as f32;
    Event::Pointer(p)
}
