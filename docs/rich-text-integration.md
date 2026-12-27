# Rich text/editor integration pattern

ETUI keeps rich editors as component-owned widgets (no built-in rich text model in core).

## Recommended pattern (OpenWrite)

1. Add dependency: `etui-openwrite`.
2. Create the editor widget:
   - `let editor = OpenWriteEditor::new(doc).on_change(|doc| { /* app owns state */ });`
3. Mount in the retained tree as a normal `WidgetNode`.
4. Wire focus/IME through the normal ETUI flow:
   - dispatch events to `WidgetTree`/`Ui`
   - when focused widget provides `TextInputClient` (OpenWrite does), backend sets IME context/cursor area.
5. Use platform clipboard (`EventCtx`/`PlatformCtx`) for copy/paste actions.

## Notes
- OpenWrite owns its document model; the app observes changes via callback.
- For plain text, use `TextInput`/`TextArea`; for code, use `CodeEditor`.
