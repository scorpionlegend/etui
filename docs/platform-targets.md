# Platform targets (foundation)

ETUI currently targets desktop first (winit backend). Broader targets are tracked here.

## Current
- **Desktop (Windows/macOS/Linux)**: `etui-platform` + `etui-backend-winit` (Windows render/present path implemented).

## Scaffolds added
- `etui-backend-web` (wasm/web) - scaffold crate, backend not implemented.
- `etui-backend-android` - scaffold crate, backend not implemented.
- `etui-backend-ios` - scaffold crate, backend not implemented.
- `etui-backend-embedded` (framebuffer/embedded) - scaffold crate, backend not implemented.

## Next steps
- **Web**: implement `Platform`/`WindowBackend` on wasm (winit web or custom DOM/canvas), canvas/WebGPU renderer integration, text/clipboard/IME bindings.
- **Mobile (Android/iOS)**: winit/mobile lifecycle integration, touch/IME, renderer surface.
- **Embedded**: no_std-friendly core path evaluation, framebuffer renderer, input event injection.
