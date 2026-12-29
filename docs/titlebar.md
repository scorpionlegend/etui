# Native title-bar integration

ETUI exposes a reusable, backend-owned title-bar integration API.

## Platform API (`etui-platform`)

- `WindowOptions::title_bar` / `TitleBarOptions { mode, content_height }`
- `TitleBarMode::{Native, OverlayContent}` (fallback to native when unsupported)
- `WindowBackend::titlebar_metrics()` -> `TitleBarMetrics { overlay_supported, inset_top, caption_buttons_width, leading_inset }`
- `WindowBackend::set_titlebar_drag_rects(&[Rect])` for draggable regions (backend may ignore)
- `PlatformCapabilities::native_titlebar_overlay`

## Layout (`etui-widgets`)

Use `TitleBar` to reserve native caption insets and place custom content:

```rust
use etui::prelude::*;
use etui::widgets::TitleBar;

let metrics = window.titlebar_metrics();
let bar = WidgetNode::new(TitleBar::new().metrics(metrics.inset_top, metrics.leading_inset, metrics.caption_buttons_width))
    .child(WidgetNode::new(Row::new(8.0).align(Align::Center))
        .child(WidgetNode::new(Button::new("+ New tab")))
        .child(WidgetNode::new(Label::new("Tab 1"))));
```

When overlay is supported, report drag rectangles in logical window coordinates:

```rust
let w = window.size().width;
let drag = Rect::new(
    metrics.leading_inset,
    0.0,
    (w - metrics.leading_inset - metrics.caption_buttons_width).max(0.0),
    metrics.inset_top.max(40.0),
);
window.set_titlebar_drag_rects(&[drag]);
```

## Example

- `crates/etui-backend-winit/examples/titlebar_demo.rs`
- Run: `cargo run -p etui-backend-winit --example titlebar_demo`

## Platform status / limitations

- **Windows (`etui-backend-winit`)**: real overlay integration implemented (DWM frame extension + `WM_NCCALCSIZE` + `WM_NCHITTEST` subclass). DWM caption buttons are preserved via `DwmDefWindowProc`; drag rectangles are app-declared; resize borders are handled manually. Best-effort and needs manual Windows validation.
- **macOS (`etui-backend-winit`)**: transparent titlebar + fullsize content view enabled, with traffic-light leading inset metrics. Drag rects trigger native `drag_window()` on primary mouse down (best-effort). Traffic-light position is not repositioned by ETUI (winit limitation); manual macOS validation pending.
- **Linux (`etui-backend-winit`)**: native-decoration integration path is wired, but overlay content inside the native title bar is reported as unsupported (`overlay_supported == false`) because Linux X11/Wayland/compositor behavior is not uniform and preserving native controls rules out generic CSD. Cross-platform `drag_window()` handling is wired for overlay-capable paths.
- **Other platforms**: fallback to native title bar (`overlay_supported == false`).
- Apps should always handle `overlay_supported == false` and keep a native-title-bar fallback layout.
