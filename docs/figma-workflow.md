# Figma workflow (foundation)

This is a lightweight workflow for moving design tokens/components from Figma into ETUI.

## Tokens
- Export Figma variables/tokens (color, radius, spacing, typography) as JSON.
- Map them to ETUI `Theme` / `StyleTheme` tokens (`background`, `surface`, `text`, `muted_text`, `accent`, `accent_text`, `border`, `font_size`, `line_height`, `spacing`, `radius`).
- Apply at runtime with `Ui::with_theme(...)` or `StyleTheme::from_tokens(...)` / `set_theme(...)`.

## Components
- Map Figma components to ETUI widgets (`Button`, `TextInput`, `Checkbox`, `Slider`, etc.).
- For static screens, use `.etui` markup; for dynamic screens, compose `WidgetNode`s in Rust.
- Use `etui-tools check <file.etui>` for markup diagnostics and `etui-tools lsp` for editor diagnostics.

## Preview
- Use `etui-viewer <file.etui>` to preview a `.etui` file (reloads on file changes/events).

## Next steps
- Add a token JSON importer (`figma tokens -> Theme/StyleTheme`).
- Add component mapping/codegen conventions.
