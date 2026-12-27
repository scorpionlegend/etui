//! Browser DOM/canvas event-loop binding (wasm).

#[cfg(feature = "web-dom")]
use wasm_bindgen::JsCast;
#[cfg(feature = "web-dom")]
use wasm_bindgen::prelude::*;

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