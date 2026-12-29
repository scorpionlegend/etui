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

// --- more DOM listener wiring (web-dom) ---

#[cfg(feature = "web-dom")]
use etui_core::ime::ImeEvent;

#[cfg(feature = "web-dom")]
pub fn attach_window_keyboard_listeners(sink: Rc<RefCell<dyn FnMut(Event)>>) -> Result<DomListeners, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let target: web_sys::EventTarget = window.clone().into();
    let mut entries: Vec<(String, DomClosure)> = Vec::new();
    for (name, pressed) in [("keydown", true), ("keyup", false)] {
        let sink = sink.clone();
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            if let Ok(ke) = e.dyn_into::<web_sys::KeyboardEvent>() {
                (sink.borrow_mut())(keyboard_event_from_dom(&ke, pressed));
            }
        });
        target.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())?;
        entries.push((name.to_string(), cb));
    }
    Ok(DomListeners { target, entries })
}

#[cfg(feature = "web-dom")]
pub fn attach_canvas_wheel_listener(canvas_id: &str, sink: Rc<RefCell<dyn FnMut(Event)>>) -> Result<DomListeners, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas: web_sys::HtmlCanvasElement = doc.get_element_by_id(canvas_id).ok_or_else(|| JsValue::from_str("canvas not found"))?.dyn_into()?;
    let target: web_sys::EventTarget = canvas.into();
    let mut entries: Vec<(String, DomClosure)> = Vec::new();
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Ok(we) = e.dyn_into::<web_sys::WheelEvent>() {
            (sink.borrow_mut())(wheel_event_from_dom(&we));
        }
    });
    target.add_event_listener_with_callback("wheel", cb.as_ref().unchecked_ref())?;
    entries.push(("wheel".to_string(), cb));
    Ok(DomListeners { target, entries })
}

#[cfg(feature = "web-dom")]
pub fn attach_canvas_pointerevent_listeners(canvas_id: &str, sink: Rc<RefCell<dyn FnMut(Event)>>) -> Result<DomListeners, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas: web_sys::HtmlCanvasElement = doc.get_element_by_id(canvas_id).ok_or_else(|| JsValue::from_str("canvas not found"))?.dyn_into()?;
    let target: web_sys::EventTarget = canvas.into();
    let mut entries: Vec<(String, DomClosure)> = Vec::new();
    let mut add = |name: &str, kind: PointerKind| -> Result<(), JsValue> {
        let sink = sink.clone();
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            if let Ok(pe) = e.dyn_into::<web_sys::PointerEvent>() {
                (sink.borrow_mut())(pointer_event_from_dom_pointer(&pe, kind));
            }
        });
        target.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())?;
        entries.push((name.to_string(), cb));
        Ok(())
    };
    add("pointerdown", PointerKind::Down)?;
    add("pointermove", PointerKind::Move)?;
    add("pointerup", PointerKind::Up)?;
    add("pointerleave", PointerKind::Leave)?;
    add("pointercancel", PointerKind::Cancel)?;
    Ok(DomListeners { target, entries })
}

#[cfg(feature = "web-dom")]
pub fn attach_window_resize_listener(sink: Rc<RefCell<dyn FnMut(u32, u32)>>) -> Result<DomListeners, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let target: web_sys::EventTarget = window.clone().into();
    let mut entries: Vec<(String, DomClosure)> = Vec::new();
    let win = window.clone();
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
        let w = win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(800.0) as u32;
        let h = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(600.0) as u32;
        (sink.borrow_mut())(w, h);
    });
    target.add_event_listener_with_callback("resize", cb.as_ref().unchecked_ref())?;
    entries.push(("resize".to_string(), cb));
    Ok(DomListeners { target, entries })
}

#[cfg(feature = "web-dom")]
pub fn attach_composition_listeners(target_id: &str, sink: Rc<RefCell<dyn FnMut(Event)>>) -> Result<DomListeners, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("no document"))?;
    let el = doc.get_element_by_id(target_id).ok_or_else(|| JsValue::from_str("target not found"))?;
    let target: web_sys::EventTarget = el.into();
    let mut entries: Vec<(String, DomClosure)> = Vec::new();

    let sink2 = sink.clone();
    let start = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
        (sink2.borrow_mut())(Event::Ime(ImeEvent::Start));
    });
    target.add_event_listener_with_callback("compositionstart", start.as_ref().unchecked_ref())?;
    entries.push(("compositionstart".to_string(), start));

    let sink2 = sink.clone();
    let update = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Ok(ce) = e.dyn_into::<web_sys::CompositionEvent>() {
            let data = ce.data().unwrap_or_default();
            (sink2.borrow_mut())(Event::Ime(ImeEvent::Update { text: data, cursor: None }));
        }
    });
    target.add_event_listener_with_callback("compositionupdate", update.as_ref().unchecked_ref())?;
    entries.push(("compositionupdate".to_string(), update));

    let sink2 = sink.clone();
    let end = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Ok(ce) = e.dyn_into::<web_sys::CompositionEvent>() {
            let data = ce.data().unwrap_or_default();
            if !data.is_empty() { (sink2.borrow_mut())(Event::Ime(ImeEvent::Commit(data))); }
            (sink2.borrow_mut())(Event::Ime(ImeEvent::End));
        }
    });
    target.add_event_listener_with_callback("compositionend", end.as_ref().unchecked_ref())?;
    entries.push(("compositionend".to_string(), end));

    let sink2 = sink.clone();
    let input = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Ok(ie) = e.dyn_into::<web_sys::InputEvent>() {
            if ie.is_composing() { return; }
            if let Some(data) = ie.data() {
                if !data.is_empty() { (sink2.borrow_mut())(Event::Text(data)); }
            }
        }
    });
    target.add_event_listener_with_callback("input", input.as_ref().unchecked_ref())?;
    entries.push(("input".to_string(), input));

    Ok(DomListeners { target, entries })
}

#[cfg(feature = "web-dom")]
pub async fn clipboard_read_text() -> Result<String, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let nav = window.navigator();
    let clipboard = nav.clipboard();
    let promise = clipboard.read_text();
    let value = wasm_bindgen_futures::JsFuture::from(promise).await?;
    Ok(value.as_string().unwrap_or_default())
}

#[cfg(feature = "web-dom")]
pub async fn clipboard_write_text(text: &str) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let nav = window.navigator();
    let clipboard = nav.clipboard();
    let promise = clipboard.write_text(text);
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await?;
    Ok(())
}

/// Simple holder for wasm app integration.
#[cfg(feature = "web-dom")]
pub struct WebRunner {
    pub listeners: Vec<DomListeners>,
    pub raf: Option<RafLoop>,
}

#[cfg(feature = "web-dom")]
impl WebRunner {
    pub fn new() -> Self { Self { listeners: Vec::new(), raf: None } }
    pub fn push_listeners(&mut self, l: DomListeners) { self.listeners.push(l); }
    pub fn set_raf(&mut self, raf: RafLoop) { self.raf = Some(raf); }
    pub fn shutdown(self) {
        if let Some(raf) = self.raf { raf.stop(); }
        for l in self.listeners { let _ = l.detach(); }
    }
}


/// Combined DOM listeners for a mounted canvas.
#[cfg(feature = "web-dom")]
pub struct WebMount {
    _pointer: DomListeners,
    _wheel: DomListeners,
    _keyboard: DomListeners,
}

#[cfg(feature = "web-dom")]
impl WebMount {
    /// Detaches listeners.
    pub fn detach(self) -> Result<(), JsValue> {
        self._pointer.detach()?;
        self._wheel.detach()?;
        self._keyboard.detach()?;
        Ok(())
    }
}

/// Mounts pointer/wheel/keyboard DOM listeners for a canvas id.
#[cfg(feature = "web-dom")]
pub fn mount_canvas(canvas_id: &str, sink: Rc<RefCell<dyn FnMut(Event)>>) -> Result<WebMount, JsValue> {
    let pointer = attach_canvas_pointer_listeners(canvas_id, sink.clone())?;
    let wheel = attach_canvas_wheel_listener(canvas_id, sink.clone())?;
    let keyboard = attach_window_keyboard_listeners(sink)?;
    Ok(WebMount { _pointer: pointer, _wheel: wheel, _keyboard: keyboard })
}
