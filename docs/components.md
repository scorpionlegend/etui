# ETUI `.etui` Components (runtime)

Status: **partial / in-progress**. Parser+lowering existed before; this adds a retained runtime.

## What works

- **ComponentLibrary**: collect `<component name="...">` defs from markup; `merge()`, `from_source()`, `from_source_with_imports(resolver)`.
- **ComponentInstance** (Rust-instantiable):
  - `ComponentInstance::new(def, Registry::builtin(), library)`
  - `set_prop(name, value)` / `prop(name)` / `set_callback(name, cb)`
  - `set_shared_prop(name, SharedValue)` + `tick(clock)` detects shared updates
  - `render(clock)` rebuilds only when dirty; exposes `dependencies()`
  - `set_state/snap_state/tick` drives markup `<state>`/`<transition>` via `etui_widgets::state::StateMachine`
- **Rust custom components in markup**: register with `CustomComponentRegistry` and pass via `with_customs()`.
- **Composition**: nested component instances + `<slot/>` content.
- **Bindings**: `Bindings`/`BindingValue`/`SharedValue` resolve `@name` refs; dependency roots tracked during render.

## Example (Rust)

```rust
use etui_markup::{ComponentInstance, ComponentLibrary, Registry, SharedValue, BindingValue};
use etui_widgets::animation::ManualClock;

let src = r#"<component name='Greeting'><prop name='who' default='World'/><label text='@who'/></component>"#;
let lib = ComponentLibrary::from_source(src).unwrap();
let def = lib.get("greeting").unwrap().clone();
let mut inst = ComponentInstance::new(def, Registry::builtin(), lib);
inst.set_prop("who", "ETUI");
let nodes = inst.render(None);
```

## Mounting in a running app

```rust
use etui_markup::{ComponentInstance, ComponentLibrary, Registry, MountedComponents};

let lib = ComponentLibrary::from_source(src).unwrap();
let def = lib.get("greeting").unwrap().clone();
let mut mounted = MountedComponents::new();
mounted.install_auto_sync_with_waker(&mut ui, || { /* request redraw */ });
let handle = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));

// later: live update (no manual sync/re-lower in normal use)
handle.set_prop("who", "ETUI");
ui.layout(&mut text, viewport); // pre-layout hook auto-syncs dirty components
```

Manual `handle.sync(&mut node, clock)` remains available for advanced use.

## Bindings / events (partial)

- **Parent->child SharedValue propagation**: single-segment `@prop` bindings preserve `SharedValue` identity when passed to child component props; updating the shared value marks dependent mounted instances dirty (via shared version tracking/wakers).
- **Managed subscriptions**: `SharedValue::subscribe()` returns a `Subscription` handle (drop/disconnect); `SharedValue::set()` skips redundant notifications when value is unchanged; `set_force()` notifies unconditionally. `ComponentHandle` tracks per-prop subscriptions (rebind replaces only that prop), clears them on unmount, and resubscribes known shared props when waker is set.
- **Two-way (supported inputs)**: `bind-checked="@prop"` (checkbox), `bind-value="@prop"` (slider/spinbox), and `bind-value="@prop"` (text-input) wire initial value + change callback to a `SharedValue` (guarded against redundant updates). TextInput also supports `bind_source(...)`/`on_change(...)` for Rust API parity; external source sync preserves cursor/selection and skips active preedit.
- **Typed callbacks**: `CallbackArg` + `set_typed_callback`/`insert_typed_callback`/`emit` (backward compat with no-arg callbacks kept).

## Reconciliation / keys

- Lowered widget nodes carry an optional stable `key` (`key="..."` attribute in `.etui`, binding-resolved). `reconcile_children` preserves matching node identity by key (preferred) or by positional kind match for unkeyed siblings.
- Duplicate sibling keys produce a lower diagnostic.
- On same-kind match, the new widget is installed after `Widget::transfer_state(old)` copies transient UI state. Implemented: TextInput (caret/selection/preedit/scroll/focus state), ScrollView (offset/stick-to-bottom), Button/Checkbox/Switch/RadioButton/Slider/SpinBox/ComboBox (hover/focus/pressed/drag/open transient state). Bound semantic values are not overwritten by transfer.

## Limitations

- Auto-sync is via Ui pre-layout hook; app still requests redraw from the waker/callback.
- Declarative parent->child wiring is SharedValue-based (managed subscriptions + no-redundant-notify guards), but not a full dependency graph solver for arbitrary computed expressions.
- Two-way bindings implemented for checkbox/slider/spinbox (`bind-checked`/`bind-value`) and text-input (`bind-value`/bind_source); switch/combo/radio/text-area/code-editor not wired yet.
- No per-node invalidation inside a lowered component; dirty instance re-lowers its subtree (component-granularity invalidation) then reconciles.
- Reconciliation preserves identity/state for widgets with transfer_state hooks; other widget kinds keep identity when kind matches but may reset internal state on rerender.
- Import resolution is caller-provided (no filesystem policy in markup crate).
- Typed event payload propagation is basic (CallbackArg); no DOM-like bubbling across mounted component boundaries.
