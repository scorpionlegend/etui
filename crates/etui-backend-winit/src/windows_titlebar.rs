//! Windows native title-bar overlay integration (best-effort but functional).
//! Keeps native decorations/caption buttons via DWM while exposing the top client area
//! for custom content and app-declared drag rectangles.

#![cfg(target_os = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;

use etui_core::geometry::Rect;
use etui_platform::window::TitleBarMetrics;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmDefWindowProc, DwmExtendFrameIntoClientArea};
use windows_sys::Win32::Foundation::RECT as WinRect;
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowPlacement, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT,
    HTCAPTION, HTCLIENT, HTCLOSE, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, SM_CXPADDEDBORDER,
    SM_CXSIZEFRAME, SM_CXFRAME, SM_CYCAPTION, SM_CYFRAME, SW_MAXIMIZE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WINDOWPLACEMENT,
    WM_NCCALCSIZE, WM_NCHITTEST, WM_WINDOWPOSCHANGED,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

const SUBCLASS_ID: usize = 0x5442_4152; // "TBAR"

#[derive(Clone, Default)]
struct State {
    enabled: bool,
    height_logical: f32,
    drag_rects: Vec<Rect>,
    scale: f32,
    frame_apply_count: u8,
    caption_buttons_width_logical: f32,
}

thread_local! {
    static STATES: RefCell<HashMap<isize, State>> = RefCell::new(HashMap::new());
}

pub fn hwnd_of(window: &Window) -> Option<HWND> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return None; };
    Some(win32.hwnd.get() as HWND)
}

pub fn metrics_for_window(window: &Window, requested_height: f32, overlay_supported: bool) -> TitleBarMetrics {
    let scale = window.scale_factor().max(1.0) as f32;
    let caption = unsafe { GetSystemMetrics(SM_CYCAPTION) } as f32 / scale;
    let frame = unsafe { GetSystemMetrics(SM_CXSIZEFRAME) } as f32 / scale;
    let pad = unsafe { GetSystemMetrics(SM_CXPADDEDBORDER) } as f32 / scale;
    let height = requested_height.max(caption + frame + pad).max(32.0);
    // Approximation; actual caption button bounds depend on theme/DPI.
    let caption_buttons_width = (height * 3.5).max(138.0);
    TitleBarMetrics {
        overlay_supported,
        inset_top: if overlay_supported { height } else { 0.0 },
        caption_buttons_width: if overlay_supported { caption_buttons_width } else { 0.0 },
        leading_inset: 0.0,
    }
}

pub fn install(window: &Window, height_logical: f32) -> Option<isize> {
    let hwnd = hwnd_of(window)?;
    let key = hwnd as isize;
    let scale = window.scale_factor().max(1.0) as f32;
    STATES.with(|s| {
        s.borrow_mut().insert(
            key,
            State {
                enabled: true,
                height_logical,
                drag_rects: Vec::new(),
                scale,
                frame_apply_count: 0,
                caption_buttons_width_logical: (height_logical * 3.5).max(138.0),
            },
        )
    });
    let installed = unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0) };
    if installed == 0 {
        STATES.with(|s| s.borrow_mut().remove(&key));
        return None;
    }
    // Extend frame into client area so DWM keeps shadow/composition.
    let margins = MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: 1,
        cyBottomHeight: 0,
    };
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        // Force NCCALCSIZE so the subclass takes effect (window was already created).
        let mut rc = std::mem::zeroed();
        let _ = GetWindowRect(hwnd, &mut rc);
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let _ = SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            rc.left,
            rc.top,
            w,
            h,
            SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // Ensure a repaint picks up the new client area.
        let _ = windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    Some(key)
}

pub fn uninstall(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let _ = RemoveWindowSubclass(hwnd as HWND, Some(subclass_proc), SUBCLASS_ID);
    }
    STATES.with(|s| s.borrow_mut().remove(&hwnd));
}

pub fn set_drag_rects(hwnd: isize, rects: Vec<Rect>) {
    if hwnd == 0 {
        return;
    }
    STATES.with(|s| {
        if let Some(st) = s.borrow_mut().get_mut(&hwnd) {
            st.drag_rects = rects;
        }
    });
}

pub fn set_scale(hwnd: isize, scale: f32) {
    if hwnd == 0 {
        return;
    }
    STATES.with(|s| {
        if let Some(st) = s.borrow_mut().get_mut(&hwnd) {
            st.scale = scale.max(1.0);
        }
    });
}

pub fn set_height(hwnd: isize, height_logical: f32) {
    if hwnd == 0 {
        return;
    }
    STATES.with(|s| {
        if let Some(st) = s.borrow_mut().get_mut(&hwnd) {
            st.height_logical = height_logical.max(0.0);
        }
    });
}

pub fn set_caption_buttons_width(hwnd: isize, width_logical: f32) {
    if hwnd == 0 { return; }
    STATES.with(|s| { if let Some(st) = s.borrow_mut().get_mut(&hwnd) { st.caption_buttons_width_logical = width_logical.max(0.0); } });
}

pub fn ensure_frame(hwnd: isize) {
    if hwnd == 0 { return; }
    unsafe {
        let hwnd = hwnd as HWND;
        let mut rc = std::mem::zeroed();
        let _ = GetWindowRect(hwnd, &mut rc);
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let _ = SetWindowPos(hwnd, std::ptr::null_mut(), rc.left, rc.top, w, h, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn is_maximized(hwnd: HWND) -> bool {
    unsafe {
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) != 0 {
            return placement.showCmd as i32 == SW_MAXIMIZE as i32;
        }
    }
    false
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref: usize,
) -> LRESULT {
    let key = hwnd as isize;
    let state = STATES
        .with(|s| s.borrow().get(&key).cloned())
        .unwrap_or_default();
    if !state.enabled {
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }

    if msg == WM_WINDOWPOSCHANGED && state.frame_apply_count < 2 {
        // Winit may do extra setup after creation; force NCCALCSIZE a couple of times.
        STATES.with(|s| { if let Some(st) = s.borrow_mut().get_mut(&key) { st.frame_apply_count += 1; } });
        unsafe {
            let mut rc = std::mem::zeroed();
            let _ = GetWindowRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let _ = SetWindowPos(hwnd, std::ptr::null_mut(), rc.left, rc.top, w, h, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        // fall through to default handling
    }

    if msg == WM_NCCALCSIZE && wparam != 0 {
        // Remove the standard title bar but keep resize behavior by handling hit-testing.
        // When maximized, inset by frame size so content isn't off-screen.
        let params = lparam as *mut windows_sys::Win32::UI::WindowsAndMessaging::NCCALCSIZE_PARAMS;
        if !params.is_null() {
            let frame_x = unsafe { GetSystemMetrics(SM_CXFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) };
            let frame_y = unsafe { GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) };
            if is_maximized(hwnd) {
                (*params).rgrc[0].top += frame_y;
                (*params).rgrc[0].left += frame_x;
                (*params).rgrc[0].right -= frame_x;
                (*params).rgrc[0].bottom -= frame_y;
            }
        }
        return 0;
    }

    if msg == WM_NCHITTEST {
        // Let DWM handle caption buttons first.
        let mut hit: LRESULT = 0;
        let handled = unsafe { DwmDefWindowProc(hwnd, msg, wparam, lparam, &mut hit) };
        if handled != 0 && hit != HTCLIENT as LRESULT {
            return hit;
        }

        let x = (lparam as i32 & 0xFFFF) as i16 as i32;
        let y = ((lparam as i32 >> 16) & 0xFFFF) as i16 as i32;
        let mut pt = POINT { x, y };
        unsafe {
            let _ = windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
        }
        let mut rc = std::mem::zeroed();
        unsafe {
            let _ = GetWindowRect(hwnd, &mut rc);
        }
        let w = (rc.right - rc.left).max(0);
        let h = (rc.bottom - rc.top).max(0);
        let frame_x = unsafe { GetSystemMetrics(SM_CXFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) };
        let frame_y = unsafe { GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) };

        // Resize borders (when not maximized).
        if !is_maximized(hwnd) {
            let on_left = pt.x < frame_x;
            let on_right = pt.x >= w - frame_x;
            let on_top = pt.y < frame_y;
            let on_bottom = pt.y >= h - frame_y;
            let res = match (on_left, on_right, on_top, on_bottom) {
                (true, _, true, _) => Some(HTTOPLEFT),
                (_, true, true, _) => Some(HTTOPRIGHT),
                (true, _, _, true) => Some(HTBOTTOMLEFT),
                (_, true, _, true) => Some(HTBOTTOMRIGHT),
                (true, _, _, _) => Some(HTLEFT),
                (_, true, _, _) => Some(HTRIGHT),
                (_, _, true, _) => Some(HTTOP),
                (_, _, _, true) => Some(HTBOTTOM),
                _ => None,
            };
            if let Some(r) = res {
                return r as LRESULT;
            }
        }

        let scale = state.scale.max(1.0);
        let lx = pt.x as f32 / scale;
        let ly = pt.y as f32 / scale;
        let top_h = state.height_logical;
        if ly >= 0.0 && ly < top_h {
            // Native caption buttons area (right side).
            let mut client_rc: WinRect = unsafe { std::mem::zeroed() };
            unsafe { let _ = GetClientRect(hwnd, &mut client_rc); }
            let client_w_logical = (client_rc.right - client_rc.left) as f32 / scale;
            let cap_w = state.caption_buttons_width_logical.max(0.0);
            let cap_left = client_w_logical - cap_w;
            if cap_w > 0.0 && lx >= cap_left && lx < client_w_logical {
                let btn_w = (cap_w / 3.0).max(1.0);
                let idx = ((lx - cap_left) / btn_w).floor() as i32;
                return match idx {
                    0 => HTMINBUTTON as LRESULT,
                    1 => HTMAXBUTTON as LRESULT,
                    _ => HTCLOSE as LRESULT,
                };
            }

            // If no explicit drag rects, the whole title-bar area is draggable.
            if state.drag_rects.is_empty() {
                return HTCAPTION as LRESULT;
            }
            for r in &state.drag_rects {
                if lx >= r.x && lx <= r.x + r.width && ly >= r.y && ly <= r.y + r.height {
                    return HTCAPTION as LRESULT;
                }
            }
            return HTCLIENT as LRESULT;
        }
        // Let default processing decide.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }

    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
