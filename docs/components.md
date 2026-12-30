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

## Limitations

- Auto-sync is via Ui pre-layout hook; app still requests redraw from the waker/callback.
- No automatic parent->child live prop propagation through a retained declarative tree; host wires handles/shared values.
- No two-way form binding syntax (`bind:`) yet.
- No per-node invalidation inside a lowered component; dirty instance re-lowers its subtree (component-granularity invalidation).
- Import resolution is caller-provided (no filesystem policy in markup crate).
- Rust<->markup event bridge is callback-based; no typed event payloads yet.
