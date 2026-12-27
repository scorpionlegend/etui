# ETUI v0.1.2

Patch release with backend rendering/present wiring and framework API additions.

## Highlights

- **Winit backend rendering/present (Windows):** render `Scene` via `etui-render-software` and present to the window (GDI blit path). (Cross-platform present still pending.)
- **File dialogs (framework):** `etui-platform` dialog types/API (`FileDialogOptions`, `FileFilter`, open/save/folder) with winit backend `rfd` implementation.
- **UI text-system ergonomics:** `Ui::with_text_system` / `set_text_system` / `layout_auto` / `paint_auto`.
- **MenuBar app wiring:** `MenuBar::on_select(...)` callback for action handling.

## Notes

- Includes post-`v0.1.1` backend render/present fix.
- CJK IME manual validation remains pending on enabled desktop IME sessions.
