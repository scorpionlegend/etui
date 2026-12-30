//! Runtime for declarative `.etui` components.
//!
//! This provides a retained component instance that can be created from Rust,
//! configured with properties/callbacks, rendered to widget nodes, and updated
//! when bindings or states change.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use etui::widgets::{WidgetNode, animation::Clock, animation::Easing, state::{StateDef as WidgetStateDef, StateMachine, TransitionSpec}};
use etui::core::accessibility::{AccessNode, Role};
use etui::core::event::{Event, EventResult};
use etui::core::geometry::{Constraints, Rect, Size};
use etui::widgets::context::{EventCtx, LayoutCtx, MeasureCtx, PaintCtx};
use etui::widgets::Widget;

use crate::ast::{AttributeValue, Element, Node};
use crate::bindings::{BindingValue, Bindings, DependencyTracker, SharedValue};
use crate::components::{ComponentDef, ComponentLibrary};
use crate::lower::{LowerOptions, LowerResult, lower_element_with_options};
use crate::registry::{Registry, kebab_case};

/// A Rust-defined custom component builder usable from markup.
pub type CustomBuilder = Arc<dyn Fn(&ComponentContext) -> Option<WidgetNode> + Send + Sync>;

/// Context passed to custom Rust component builders.
pub struct ComponentContext {
    pub name: String,
    pub props: Bindings,
    pub children: Vec<WidgetNode>,
}

impl ComponentContext {
    #[must_use]
    pub fn prop_string(&self, name: &str) -> Option<String> {
        self.props.get(&[name.to_owned()]).and_then(|v| v.as_str_owned())
    }
    #[must_use]
    pub fn prop_number(&self, name: &str) -> Option<f32> {
        self.props.get(&[name.to_owned()]).and_then(|v| v.as_number())
    }
    #[must_use]
    pub fn prop_bool(&self, name: &str) -> Option<bool> {
        self.props.get(&[name.to_owned()]).and_then(|v| v.as_bool())
    }
}

/// Registry for Rust-defined components available to markup lowering.
#[derive(Clone, Default)]
pub struct CustomComponentRegistry {
    builders: HashMap<String, CustomBuilder>,
}

impl CustomComponentRegistry {
    #[must_use] pub fn new() -> Self { Self::default() }
    pub fn register<F>(&mut self, name: impl Into<String>, builder: F)
    where F: Fn(&ComponentContext) -> Option<WidgetNode> + Send + Sync + 'static {
        self.builders.insert(kebab_case(&name.into()), Arc::new(builder));
    }
    #[must_use] pub fn get(&self, name: &str) -> Option<CustomBuilder> {
        self.builders.get(&kebab_case(name)).cloned()
    }
}

/// Property metadata for a component instance.
#[derive(Clone, Debug)]
pub struct PropSpec {
    pub name: String,
    pub default: Option<BindingValue>,
}

#[derive(Clone, Debug)]
struct StateSpec {
    name: String,
    properties: HashMap<String, f32>,
}

#[derive(Clone, Debug)]
struct TransitionSpecMeta {
    from: Option<String>,
    to: Option<String>,
    duration_ms: u64,
    easing: Easing,
}

/// A retained, configurable instance of a declarative component.
pub struct ComponentInstance {
    def: ComponentDef,
    registry: Registry,
    library: ComponentLibrary,
    customs: CustomComponentRegistry,
    props: Bindings,
    callbacks: Bindings,
    shared_versions: HashMap<String, u64>,
    shared_values: HashMap<String, SharedValue>,
    dirty: bool,
    last_roots: Vec<WidgetNode>,
    dependencies: HashSet<String>,
    state_machine: Option<StateMachine>,
    state_specs: Vec<StateSpec>,
    transitions: Vec<TransitionSpecMeta>,
    /// Optional slot content builder.
    slot_builder: Option<Box<dyn Fn() -> Vec<WidgetNode> + Send + Sync>>,
}

impl ComponentInstance {
    #[must_use]
    pub fn new(def: ComponentDef, registry: Registry, library: ComponentLibrary) -> Self {
        let mut inst = Self {
            def,
            registry,
            library,
            customs: CustomComponentRegistry::new(),
            props: Bindings::new(),
            callbacks: Bindings::new(),
            shared_versions: HashMap::new(),
            shared_values: HashMap::new(),
            dirty: true,
            last_roots: Vec::new(),
            dependencies: HashSet::new(),
            state_machine: None,
            state_specs: Vec::new(),
            transitions: Vec::new(),
            slot_builder: None,
        };
        inst.apply_defaults();
        inst.build_state_machine();
        inst
    }

    #[must_use]
    pub fn with_customs(mut self, customs: CustomComponentRegistry) -> Self { self.customs = customs; self }

    pub fn set_custom_components(&mut self, customs: CustomComponentRegistry) { self.customs = customs; self.dirty = true; }

    fn apply_defaults(&mut self) {
        for p in &self.def.properties {
            if self.props.contains(&p.name) { continue; }
            if let Some(default) = &p.default_value {
                // parse default as bool/number/string
                let v = if let Some(b) = parse_bool(default) { BindingValue::Bool(b) }
                else if let Ok(n) = default.parse::<f32>() { BindingValue::Number(n) }
                else { BindingValue::String(default.clone()) };
                self.props.insert(p.name.clone(), BindingValue::shared(v));
            }
        }
    }

    fn build_state_machine(&mut self) {
        let mut states = Vec::new();
        let mut transitions = Vec::new();
        collect_states_transitions(&self.def.element, &mut states, &mut transitions);
        self.state_specs = states;
        self.transitions = transitions;
        if self.state_specs.is_empty() { self.state_machine = None; return; }
        let initial = self.state_specs.first().map(|s| s.name.clone()).unwrap_or_else(|| "default".into());
        let mut sm = StateMachine::new(initial.clone());
        for s in &self.state_specs {
            let mut def = WidgetStateDef::new(s.name.clone());
            for (k,v) in &s.properties { def = def.with(k.clone(), *v); }
            sm = sm.state(def);
        }
        // apply default transition if any
        if let Some(t) = self.transitions.first() {
            sm = sm.default_transition(TransitionSpec::new(std::time::Duration::from_millis(t.duration_ms), t.easing));
        }
        // per-state transition overrides
        for t in &self.transitions {
            if let (Some(_from), Some(to)) = (&t.from, &t.to) {
                // StateMachine currently has per-property transitions; keep as global fallback.
                // Named transition selection is handled in set_state.
                let _ = to;
            }
        }
        sm.snap_to(&initial);
        self.state_machine = Some(sm);
    }

    #[must_use] pub fn name(&self) -> &str { &self.def.name }

    pub fn set_prop(&mut self, name: impl Into<String>, value: impl Into<BindingValue>) {
        let name = name.into();
        let value = value.into();
        // preserve SharedValue identity if already shared
        if let Some(BindingValue::Shared(existing)) = self.props.get_raw(&[name.clone()]) {
            let changed = !binding_eq(&existing.get(), &value);
            if changed { existing.set(value); self.dirty = true; }
            return;
        }
        let changed = match (self.props.get(&[name.clone()]), &value) {
            (Some(old), newv) => !binding_eq(&old, newv),
            (None, _) => true,
        };
        self.props.insert(name, value);
        if changed { self.dirty = true; }
    }

    pub fn set_shared_prop(&mut self, name: impl Into<String>, value: SharedValue) {
        let name = name.into();
        self.shared_versions.insert(name.clone(), value.version());
        self.shared_values.insert(name.clone(), value.clone());
        self.props.insert_shared(name, value);
        self.dirty = true;
    }

    #[must_use] pub fn prop(&self, name: &str) -> Option<BindingValue> {
        self.props.get(&[name.to_owned()])
    }

    pub fn set_callback<F>(&mut self, name: impl Into<String>, cb: F)
    where F: Fn() + Send + Sync + 'static {
        self.callbacks.insert_callback(name, cb);
        self.dirty = true;
    }

    pub fn set_typed_callback<F>(&mut self, name: impl Into<String>, cb: F)
    where F: Fn(crate::bindings::CallbackArg) + Send + Sync + 'static {
        self.callbacks.insert_typed_callback(name, cb);
        self.dirty = true;
    }

    /// Sets the active named state. If a matching transition exists, it is used.
    pub fn set_state(&mut self, clock: &dyn Clock, state: impl Into<String>) {
        let state = state.into();
        if self.state_machine.is_some() {
            let (from, current_values) = {
                let sm = self.state_machine.as_ref().unwrap();
                let from = sm.current_state().to_owned();
                let mut vals = HashMap::new();
                for s in &self.state_specs { for (k, _) in &s.properties { vals.insert(k.clone(), sm.value(clock, k)); } }
                (from, vals)
            };
            if from == state { return; }
            let trans = self.transitions.iter().find(|t| t.to.as_deref() == Some(state.as_str()) && (t.from.is_none() || t.from.as_deref() == Some(from.as_str()))).cloned();
            let mut rebuilt = StateMachine::new(from.clone());
            for s in &self.state_specs {
                let mut def = WidgetStateDef::new(s.name.clone());
                for (k,v) in &s.properties { def = def.with(k.clone(), *v); }
                rebuilt = rebuilt.state(def);
            }
            let spec = trans.as_ref().map(|t| TransitionSpec::new(std::time::Duration::from_millis(t.duration_ms), t.easing)).unwrap_or_else(|| TransitionSpec::new(std::time::Duration::from_millis(200), Easing::Linear));
            rebuilt = rebuilt.default_transition(spec);
            // preserve current animated values as starting point
            rebuilt.snap_to(&from);
            // ensure current values are preserved (snap_to sets to state def; override with actual animated values)
            // we re-snap by setting a synthetic "from" state if needed: just set_state from snapped-from will animate toward target
            // For interruption correctness, set current property values directly by using a temporary state.
            let mut from_state = WidgetStateDef::new("__from__");
            for (k,v) in &current_values { from_state = from_state.with(k.clone(), *v); }
            // rebuild with temp from state
            let mut rebuilt2 = StateMachine::new("__from__".to_string());
            rebuilt2 = rebuilt2.state(from_state);
            for s in &self.state_specs {
                let mut def = WidgetStateDef::new(s.name.clone());
                for (k,v) in &s.properties { def = def.with(k.clone(), *v); }
                rebuilt2 = rebuilt2.state(def);
            }
            rebuilt2 = rebuilt2.default_transition(spec);
            rebuilt2.snap_to("__from__");
            rebuilt2.set_state(clock, state.clone());
            self.state_machine = Some(rebuilt2);
            self.props.insert("state", state);
            self.dirty = true;
        }
    }

    pub fn snap_state(&mut self, state: impl Into<String>) {
        let state = state.into();
        if let Some(sm) = &mut self.state_machine {
            sm.snap_to(&state);
            // sync animated values into props
            // (values exposed on render/tick)
            self.props.insert("state", state);
            self.dirty = true;
        }
    }

    #[must_use] pub fn current_state(&self) -> Option<&str> { self.state_machine.as_ref().map(|s| s.current_state()) }

    pub fn tick(&mut self, clock: &dyn Clock) {
        let mut changed = false;
        if let Some(sm) = &mut self.state_machine {
            if sm.is_animating(clock) {
                sm.tick(clock);
                changed = true;
            }
        }
        // detect shared prop version changes (explicit + any SharedValue in props)
        let mut shared: Vec<(String, SharedValue)> = self.shared_values.iter().map(|(k,v)| (k.clone(), v.clone())).collect();
        shared.extend(self.props.shared_entries());
        for (name, v) in shared {
            let ver = v.version();
            if self.shared_versions.get(&name).copied() != Some(ver) {
                self.shared_versions.insert(name.clone(), ver);
                self.shared_values.insert(name, v);
                changed = true;
            }
        }
        if changed { self.dirty = true; }
    }

    pub fn set_slot_builder<F>(&mut self, f: F) where F: Fn() -> Vec<WidgetNode> + Send + Sync + 'static { self.slot_builder = Some(Box::new(f)); self.dirty = true; }

    #[must_use] pub fn is_dirty(&self) -> bool { self.dirty }

    /// Renders the component to widget nodes. Rebuilds only when dirty.
    pub fn render(&mut self, clock: Option<&dyn Clock>) -> &[WidgetNode] {
        if !self.dirty { return &self.last_roots; }
        let mut merged = self.props.clone();
        merged = merged.child(&self.callbacks);
        // inject animated state values
        if let (Some(sm), Some(clock)) = (&mut self.state_machine, clock) {
            sm.tick(clock);
            for s in &self.state_specs {
                if s.name == sm.current_state() || true {
                    for (k, _) in &s.properties {
                        let v = sm.value(clock, k);
                        merged.insert(k.clone(), v);
                    }
                }
            }
            merged.insert("state", sm.current_state().to_owned());
        } else if let Some(sm) = &self.state_machine {
            merged.insert("state", sm.current_state().to_owned());
        }

        let deps = DependencyTracker::new();
        let slot_children = self.slot_builder.as_ref().map(|f| f());
        let options = LowerOptions {
            registry: &self.registry,
            components: &self.library,
            customs: Some(&self.customs),
            bindings: Some(&merged),
            dependency_tracker: Some(&deps),
            slot_children,
        };
        let result = lower_element_with_options(&self.def.element, options);
        self.dependencies = deps.roots();
        self.last_roots = result.roots;
        self.dirty = false;
        &self.last_roots
    }

    /// Forces rebuild on next render.
    pub fn invalidate(&mut self) { self.dirty = true; }

    #[must_use] pub fn dependencies(&self) -> &HashSet<String> { &self.dependencies }

    /// Takes the last rendered roots, leaving an empty vec.
    pub fn take_rendered(&mut self) -> Vec<WidgetNode> {
        std::mem::take(&mut self.last_roots)
    }

    #[must_use]
    pub fn shared_props_snapshot(&self) -> Vec<(String, SharedValue)> {
        let mut out = self.shared_values.clone().into_iter().collect::<Vec<_>>();
        for (k,v) in self.props.shared_entries() {
            if !self.shared_values.contains_key(&k) { out.push((k,v)); }
        }
        out
    }

    /// Renders and returns owned nodes (rebuilds only when dirty).
    pub fn render_owned(&mut self, clock: Option<&dyn Clock>) -> Vec<WidgetNode> {
        let _ = self.render(clock);
        self.take_rendered()
    }
}

fn binding_eq(a: &BindingValue, b: &BindingValue) -> bool {
    match (a.resolve_shared(), b.resolve_shared()) {
        (BindingValue::String(x), BindingValue::String(y)) => x == y,
        (BindingValue::Number(x), BindingValue::Number(y)) => (x-y).abs() < f32::EPSILON,
        (BindingValue::Bool(x), BindingValue::Bool(y)) => x == y,
        _ => false,
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn collect_states_transitions(el: &Element, states: &mut Vec<StateSpec>, transitions: &mut Vec<TransitionSpecMeta>) {
    for child in &el.children {
        let Node::Element(c) = child else { continue; };
        match kebab_case(&c.name).as_str() {
            "state" => {
                if let Some(name) = c.string("name") {
                    let mut props = HashMap::new();
                    for (k, v) in c.attributes.iter().filter_map(|a| a.value.as_ref().map(|v| (kebab_case(&a.name), v))) {
                        if k == "name" { continue; }
                        if let AttributeValue::Number(n) = v { props.insert(k, *n); }
                        else if let AttributeValue::String(s) = v { if let Ok(n) = s.parse::<f32>() { props.insert(k, n); } }
                    }
                    // also <set prop="x" value="1"/>
                    for n in &c.children {
                        if let Node::Element(se) = n {
                            if kebab_case(&se.name) == "set" {
                                if let (Some(pname), Some(v)) = (se.string("prop").or_else(|| se.string("name")), se.string("value").or_else(|| se.string("to"))) {
                                    if let Ok(n) = v.parse::<f32>() { props.insert(kebab_case(&pname), n); }
                                }
                            }
                        }
                    }
                    states.push(StateSpec { name: name.to_string(), properties: props });
                }
            }
            "states" => collect_states_transitions(c, states, transitions),
            "transition" => {
                transitions.push(TransitionSpecMeta {
                    from: c.string("from").map(|s| s.to_string()),
                    to: c.string("to").map(|s| s.to_string()),
                    duration_ms: c.number("duration").map(|n| n as u64).unwrap_or(200),
                    easing: parse_easing(c.string("easing").unwrap_or("linear")),
                });
            }
            _ => {}
        }
    }
}

fn parse_easing(s: &str) -> Easing {
    match kebab_case(s).as_str() {
        "linear" => Easing::Linear,
        "ease-in" | "quad-in" => Easing::QuadIn,
        "ease-out" | "quad-out" => Easing::QuadOut,
        "ease-in-out" | "quad-in-out" => Easing::QuadInOut,
        "cubic-in" => Easing::CubicIn,
        "cubic-out" => Easing::CubicOut,
        "cubic-in-out" => Easing::CubicInOut,
        _ => Easing::Linear,
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use etui::widgets::animation::ManualClock;

    fn lib_from(src: &str) -> ComponentLibrary {
        let doc = parse(src).document;
        ComponentLibrary::from_document(&doc)
    }

    #[test]
    fn component_instance_renders_and_updates_props() {
        let src = r#"<component name="Greeting"><prop name="who" default="World"/><label text="@who" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("greeting").unwrap().clone();
        let mut inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let nodes = inst.render(None);
        assert_eq!(nodes.len(), 1);
        // default used
        assert!(!inst.is_dirty());
        inst.set_prop("who", "ETUI");
        assert!(inst.is_dirty());
        let nodes2 = inst.render(None);
        assert_eq!(nodes2.len(), 1);
    }

    #[test]
    fn shared_binding_marks_dirty_via_tick() {
        let src = r#"<component name="C"><prop name="v" default="0"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let shared = SharedValue::new(BindingValue::String("a".into()));
        inst.set_shared_prop("v", shared.clone());
        let _ = inst.render(None);
        assert!(!inst.is_dirty());
        shared.set(BindingValue::String("b".into()));
        inst.tick(&ManualClock::new());
        assert!(inst.is_dirty());
        let _ = inst.render(None);
        assert!(!inst.is_dirty());
    }

    #[test]
    fn state_machine_transitions_from_markup() {
        let src = r#"
        <component name="Boxy">
            <states>
                <state name="off" opacity="0" />
                <state name="on" opacity="1" />
            </states>
            <transition from="off" to="on" duration="100" easing="linear" />
            <label text="x" />
        </component>"#;
        let lib = lib_from(src);
        let def = lib.get("boxy").unwrap().clone();
        let mut inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let mut clock = ManualClock::new();
        inst.snap_state("off");
        let _ = inst.render(Some(&clock));
        inst.set_state(&clock, "on");
        assert_eq!(inst.current_state(), Some("on"));
        clock.advance(std::time::Duration::from_millis(50));
        inst.tick(&clock);
        let _ = inst.render(Some(&clock));
        // after full duration
        clock.advance(std::time::Duration::from_millis(60));
        inst.tick(&clock);
        let _ = inst.render(Some(&clock));
        assert_eq!(inst.current_state(), Some("on"));
    }

    #[test]
    fn custom_rust_component_in_markup() {
        let src = r#"<component name="Host"><my-widget label="@name" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("host").unwrap().clone();
        let mut customs = CustomComponentRegistry::new();
        customs.register("my-widget", |ctx| {
            let label = ctx.prop_string("label").unwrap_or_default();
            Some(WidgetNode::new(etui::widgets::Label::new(label)))
        });
        let mut inst = ComponentInstance::new(def, Registry::builtin(), lib).with_customs(customs);
        inst.set_prop("name", "Hello");
        let nodes = inst.render(None);
        assert_eq!(nodes.len(), 1);
    }

    #[test]
    fn nested_component_composition_and_slot() {
        let src = r#"
        <component name="Card"><column><label text="@title" /><slot /></column></component>
        <component name="App"><Card title="Hi"><label text="Body" /></Card></component>
        "#;
        let lib = lib_from(src);
        let def = lib.get("app").unwrap().clone();
        let mut inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let nodes = inst.render(None);
        assert_eq!(nodes.len(), 1);
    }

    #[test]
    fn component_library_merge() {
        let a = lib_from(r#"<component name="A"><label text="a"/></component>"#);
        let b = lib_from(r#"<component name="B"><label text="b"/></component>"#);
        let mut m = a;
        m.merge(b);
        assert!(m.get("a").is_some());
        assert!(m.get("b").is_some());
    }

    #[test]
    fn callback_binding_registered() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let src = r#"<component name="C"><button label="Go" on-press="@go" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let hits = Arc::new(AtomicUsize::new(0));
        let hits2 = hits.clone();
        inst.set_callback("go", move || { hits2.fetch_add(1, Ordering::Relaxed); });
        let nodes = inst.render(None);
        assert_eq!(nodes.len(), 1);
        // callback is wired into lowered button; we can't click here but we ensured no error and callback stored.
        assert_eq!(hits.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn multiple_instances_independent() {
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut a = ComponentInstance::new(def.clone(), Registry::builtin(), lib.clone());
        let mut b = ComponentInstance::new(def, Registry::builtin(), lib);
        a.set_prop("v", "A");
        b.set_prop("v", "B");
        let _ = a.render(None);
        let _ = b.render(None);
        assert_eq!(a.prop("v").unwrap().as_str_owned().as_deref(), Some("A"));
        assert_eq!(b.prop("v").unwrap().as_str_owned().as_deref(), Some("B"));
    }

    #[test]
    fn mounted_component_live_prop_update_and_sync() {
        use etui::widgets::WidgetTree;
        use etui::core::geometry::Size;
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let (handle, mut node) = mount_component(inst);
        let root_id = node.id();
        assert!(handle.is_mounted());
        assert_eq!(node.children().len(), 1);

        let mut tree = WidgetTree::new(node);
        let theme = etui::widgets::Theme::default();
        let mut text = etui::render::text::SimpleTextSystem::default();
        tree.layout(&mut text, &theme, Size::new(200.0, 100.0), 1.0);

        handle.set_prop("v", "updated");
        assert!(handle.is_dirty());
        let rebuilt = handle.sync(tree.root_mut(), None);
        assert!(rebuilt);
        assert_eq!(tree.root().id(), root_id);
        assert!(!handle.is_dirty());

        handle.unmount();
        assert!(!handle.is_mounted());
    }

    #[test]
    fn mounted_component_shared_binding_propagates() {
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let inst = ComponentInstance::new(def, Registry::builtin(), lib);
        let shared = SharedValue::new(BindingValue::String("a".into()));
        let (handle, mut node) = mount_component(inst);
        handle.set_shared_prop("v", shared.clone());
        assert!(handle.sync(&mut node, None));
        shared.set(BindingValue::String("b".into()));
        handle.tick(&ManualClock::new());
        assert!(handle.is_dirty());
        assert!(handle.sync(&mut node, None));
        assert_eq!(handle.prop("v").unwrap().as_str_owned().as_deref(), Some("b"));
    }

    #[test]
    fn nested_mounted_components_independent_updates() {
        let child_src = r#"<component name="Child"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let child_lib = lib_from(child_src);
        let child_def = child_lib.get("child").unwrap().clone();
        let (h1, n1) = mount_component(ComponentInstance::new(child_def.clone(), Registry::builtin(), child_lib.clone()));
        let (h2, n2) = mount_component(ComponentInstance::new(child_def, Registry::builtin(), child_lib));
        let mut root = WidgetNode::new(MountedComponentRoot { name: "root".into() });
        root.push_child(n1);
        root.push_child(n2);
        h1.set_prop("v", "one");
        assert!(h1.sync(root.children_mut().get_mut(0).unwrap(), None));
        assert!(!h2.is_dirty());
        assert_eq!(h1.prop("v").unwrap().as_str_owned().as_deref(), Some("one"));
        assert_eq!(h2.prop("v").unwrap().as_str_owned().as_deref(), Some("x"));
    }

    #[test]
    fn mounted_components_auto_sync_before_layout_and_waker() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut ui = etui::Ui::new(etui::widgets::WidgetNode::new(etui::widgets::Panel::new()));
        let mounted = MountedComponents::new();
        let wake_count = Arc::new(AtomicUsize::new(0));
        let wc = wake_count.clone();
        mounted.install_auto_sync_with_waker(&mut ui, move || { wc.fetch_add(1, Ordering::Relaxed); });
        let handle = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));
        let mut text = etui::render::text::SimpleTextSystem::default();
        // mount_into sets dirty and pushes; initial layout will sync
        ui.layout(&mut text, etui::core::geometry::Size::new(200.0, 100.0));
        assert!(!handle.is_dirty());

        handle.set_prop("v", "updated"); // should wake
        assert!(wake_count.load(Ordering::Relaxed) >= 1);
        assert!(handle.is_dirty());
        // no manual sync: layout hook syncs
        ui.layout(&mut text, etui::core::geometry::Size::new(200.0, 100.0));
        assert!(!handle.is_dirty());
    }

    #[test]
    fn unmount_clears_subscriptions_and_no_wake_after_unmount() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut ui = etui::Ui::new(etui::widgets::WidgetNode::new(etui::widgets::Panel::new()));
        let mounted = MountedComponents::new();
        let wake_count = Arc::new(AtomicUsize::new(0));
        let wc = wake_count.clone();
        mounted.install_auto_sync_with_waker(&mut ui, move || { wc.fetch_add(1, Ordering::Relaxed); });
        let handle = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));
        let shared = SharedValue::new(BindingValue::String("a".into()));
        handle.set_shared_prop("v", shared.clone());
        assert!(shared.subscriber_count() >= 1);
        let before = wake_count.load(Ordering::Relaxed);
        handle.unmount();
        assert_eq!(shared.subscriber_count(), 0);
        shared.set(BindingValue::String("b".into()));
        assert_eq!(wake_count.load(Ordering::Relaxed), before); // no wake
    }

    #[test]
    fn shared_prop_rebind_replaces_subscription() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut ui = etui::Ui::new(etui::widgets::WidgetNode::new(etui::widgets::Panel::new()));
        let mounted = MountedComponents::new();
        let wake_count = Arc::new(AtomicUsize::new(0));
        let wc = wake_count.clone();
        mounted.install_auto_sync_with_waker(&mut ui, move || { wc.fetch_add(1, Ordering::Relaxed); });
        let handle = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));

        let s1 = SharedValue::new(BindingValue::String("a".into()));
        let s2 = SharedValue::new(BindingValue::String("b".into()));
        handle.set_shared_prop("v", s1.clone());
        assert_eq!(s1.subscriber_count(), 1);
        handle.set_shared_prop("v", s2.clone());
        assert_eq!(s1.subscriber_count(), 0); // old disconnected
        assert_eq!(s2.subscriber_count(), 1);
        let before = wake_count.load(Ordering::Relaxed);
        s1.set(BindingValue::String("z".into()));
        assert_eq!(wake_count.load(Ordering::Relaxed), before);
        s2.set(BindingValue::String("c".into()));
        assert!(wake_count.load(Ordering::Relaxed) > before);
    }

    #[test]
    fn multiple_components_share_shared_value_independently() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let src = r#"<component name="C"><prop name="v" default="x"/><label text="@v" /></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut ui = etui::Ui::new(etui::widgets::WidgetNode::new(etui::widgets::Panel::new()));
        let mounted = MountedComponents::new();
        let wake_count = Arc::new(AtomicUsize::new(0));
        let wc = wake_count.clone();
        mounted.install_auto_sync_with_waker(&mut ui, move || { wc.fetch_add(1, Ordering::Relaxed); });
        let h1 = mounted.mount_into(&mut ui, ComponentInstance::new(def.clone(), Registry::builtin(), lib.clone()));
        let h2 = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));
        let shared = SharedValue::new(BindingValue::String("a".into()));
        h1.set_shared_prop("v", shared.clone());
        h2.set_shared_prop("v", shared.clone());
        assert_eq!(shared.subscriber_count(), 2);
        let before = wake_count.load(Ordering::Relaxed);
        shared.set(BindingValue::String("b".into()));
        assert!(wake_count.load(Ordering::Relaxed) >= before + 1);
        h1.unmount();
        assert_eq!(shared.subscriber_count(), 1);
        h2.unmount();
        assert_eq!(shared.subscriber_count(), 0);
    }

    #[test]
    fn keyed_reorder_preserves_identity() {
        fn find_by_key(node: &etui::widgets::WidgetNode, key: &str) -> Option<etui::core::id::WidgetId> {
            if node.key() == Some(key) { return Some(node.id()); }
            for c in node.children() { if let Some(id) = find_by_key(c, key) { return Some(id); } }
            None
        }
        let src = r#"<component name="C"><prop name="swap" default="false"/><column><if when="@swap"><label key="b" text="B"/><label key="a" text="A"/><else><label key="a" text="A"/><label key="b" text="B"/></else></if></column></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut ui = etui::Ui::new(etui::widgets::WidgetNode::new(etui::widgets::Panel::new()));
        let mounted = MountedComponents::new();
        mounted.install_auto_sync(&mut ui);
        let handle = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));
        let mut text = etui::render::text::SimpleTextSystem::default();
        ui.layout(&mut text, etui::core::geometry::Size::new(200.0, 100.0));
        let a = find_by_key(ui.tree().root(), "a").unwrap();
        let b = find_by_key(ui.tree().root(), "b").unwrap();
        handle.set_prop("swap", true);
        ui.layout(&mut text, etui::core::geometry::Size::new(200.0, 100.0));
        assert_eq!(find_by_key(ui.tree().root(), "a"), Some(a));
        assert_eq!(find_by_key(ui.tree().root(), "b"), Some(b));
    }

    #[test]
    fn mounted_text_input_preserves_editing_state_across_rerender() {
        use etui::core::event::{Event, FocusEvent};
        use etui::core::geometry::Size;
        use etui::core::accessibility::AccessAction;
        let src = r#"<component name="C"><prop name="label" default="Name"/><prop name="value" default="hello"/><column><label text="@label"/><text-input bind-value="@value" /></column></component>"#;
        let lib = lib_from(src);
        let def = lib.get("c").unwrap().clone();
        let mut ui = etui::Ui::new(etui::widgets::WidgetNode::new(etui::widgets::Panel::new()));
        let mounted = MountedComponents::new();
        mounted.install_auto_sync(&mut ui);
        let handle = mounted.mount_into(&mut ui, ComponentInstance::new(def, Registry::builtin(), lib));
        let mut text = etui::render::text::SimpleTextSystem::default();
        ui.layout(&mut text, Size::new(300.0, 120.0));

        fn find_text_input(node: &etui::widgets::WidgetNode) -> Option<etui::core::id::WidgetId> {
            if node.widget().widget_kind() == "text-input" { return Some(node.id()); }
            for c in node.children() { if let Some(id) = find_text_input(c) { return Some(id); } }
            None
        }
        fn input_info(node: &mut etui::widgets::WidgetNode, id: etui::core::id::WidgetId) -> Option<(String, std::ops::Range<usize>)> {
            if node.id() == id {
                let any = node.widget_mut().as_any_mut()?;
                let inp = any.downcast_mut::<etui::widgets::TextInput>()?;
                return Some((inp.text().to_owned(), inp.selection()));
            }
            for c in node.children_mut() { if let Some(v) = input_info(c, id) { return Some(v); } }
            None
        }

        let input_id = find_text_input(ui.tree().root()).expect("text input");
        let mut services = etui::widgets::context::EventServices::default();
        ui.dispatch(&Event::Focus(FocusEvent::Gained), &mut services);
        let mut services = etui::widgets::context::EventServices::default();
        ui.dispatch_accessibility(input_id, AccessAction::Focus, &mut services);
        let mut services = etui::widgets::context::EventServices::default();
        ui.dispatch(&Event::Text("!".into()), &mut services);

        let (before_text, before_sel) = input_info(ui.tree_mut().root_mut(), input_id).expect("input");
        assert!(before_text.ends_with('!'));

        // trigger unrelated rerender
        handle.set_prop("label", "Renamed");
        ui.layout(&mut text, Size::new(300.0, 120.0));

        let input_id2 = find_text_input(ui.tree().root()).expect("text input after");
        assert_eq!(input_id2, input_id); // identity preserved
        let (after_text, after_sel) = input_info(ui.tree_mut().root_mut(), input_id2).expect("input after");
        assert_eq!(after_text, before_text);
        assert_eq!(after_sel, before_sel);
    }
}



/// Shared handle to a mounted component instance.
#[derive(Clone)]
pub struct ComponentHandle {
    inner: Arc<Mutex<ComponentHostState>>,
}

struct ComponentHostState {
    instance: ComponentInstance,
    dirty: bool,
    mounted: bool,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Active shared-value subscriptions per prop name (drop disconnects).
    subscriptions: HashMap<String, crate::bindings::Subscription>,
}

impl ComponentHandle {
    #[must_use]
    pub fn new(instance: ComponentInstance) -> Self {
        Self { inner: Arc::new(Mutex::new(ComponentHostState { instance, dirty: true, mounted: false, waker: None, subscriptions: HashMap::new() })) }
    }

    pub fn set_prop(&self, name: impl Into<String>, value: impl Into<BindingValue>) {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            g.instance.set_prop(name, value);
            g.dirty = true;
            g.waker.clone()
        };
        if let Some(w) = waker { w(); }
    }

    pub fn set_shared_prop(&self, name: impl Into<String>, value: SharedValue) {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            let name = name.into();
            let w = g.waker.clone();
            if let Some(w) = &w {
                // replace only this prop's subscription
                g.subscriptions.insert(name.clone(), value.subscribe(w.clone()));
            }
            g.instance.set_shared_prop(name, value);
            g.dirty = true;
            w
        };
        if let Some(w) = waker { w(); }
    }

    pub fn set_callback<F>(&self, name: impl Into<String>, cb: F)
    where F: Fn() + Send + Sync + 'static {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            g.instance.set_callback(name, cb);
            g.dirty = true;
            g.waker.clone()
        };
        if let Some(w) = waker { w(); }
    }

    pub fn set_typed_callback<F>(&self, name: impl Into<String>, cb: F)
    where F: Fn(crate::bindings::CallbackArg) + Send + Sync + 'static {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            g.instance.set_typed_callback(name, cb);
            g.dirty = true;
            g.waker.clone()
        };
        if let Some(w) = waker { w(); }
    }

    pub fn set_state(&self, clock: &dyn Clock, state: impl Into<String>) {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            g.instance.set_state(clock, state);
            g.dirty = true;
            g.waker.clone()
        };
        if let Some(w) = waker { w(); }
    }

    pub fn snap_state(&self, state: impl Into<String>) {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            g.instance.snap_state(state);
            g.dirty = true;
            g.waker.clone()
        };
        if let Some(w) = waker { w(); }
    }

    pub fn tick(&self, clock: &dyn Clock) {
        let waker = {
            let mut g = match self.inner.lock() { Ok(g) => g, Err(_) => return };
            g.instance.tick(clock);
            if g.instance.is_dirty() { g.dirty = true; g.waker.clone() } else { None }
        };
        if let Some(w) = waker { w(); }
    }

    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.inner.lock().map(|g| g.dirty || g.instance.is_dirty()).unwrap_or(false)
    }

    #[must_use]
    pub fn is_mounted(&self) -> bool {
        self.inner.lock().map(|g| g.mounted).unwrap_or(false)
    }

    pub fn set_mounted(&self, mounted: bool) {
        if let Ok(mut g) = self.inner.lock() { g.mounted = mounted; }
    }

    #[must_use]
    pub fn prop(&self, name: &str) -> Option<BindingValue> {
        self.inner.lock().ok().and_then(|g| g.instance.prop(name))
    }

    #[must_use]
    pub fn current_state(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|g| g.instance.current_state().map(|s| s.to_owned()))
    }

    pub fn with_instance<R>(&self, f: impl FnOnce(&mut ComponentInstance) -> R) -> Option<R> {
        let (r, waker) = {
            let mut g = self.inner.lock().ok()?;
            let r = f(&mut g.instance);
            let w = if g.instance.is_dirty() { g.dirty = true; g.waker.clone() } else { None };
            (r, w)
        };
        if let Some(w) = waker { w(); }
        Some(r)
    }

    /// Sets a wake callback called when the component becomes dirty.
    pub fn set_waker<F>(&self, f: F)
    where F: Fn() + Send + Sync + 'static {
        if let Ok(mut g) = self.inner.lock() { g.waker = Some(Arc::new(f)); }
    }

    /// Sets a wake callback called when the component becomes dirty.
    pub fn set_waker_arc(&self, f: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut g) = self.inner.lock() {
            g.waker = Some(f.clone());
            // resubscribe known shared props (replace existing)
            g.subscriptions.clear();
            for (k, sv) in g.instance.shared_props_snapshot() {
                g.subscriptions.insert(k, sv.subscribe(f.clone()));
            }
        }
    }

    /// Clears the wake callback.
    pub fn clear_waker(&self) {
        if let Ok(mut g) = self.inner.lock() { g.waker = None; }
    }

    /// Syncs rendered children into an already-mounted host node when dirty.
    /// Returns true if children were rebuilt/synced.
    pub fn sync(&self, node: &mut WidgetNode, clock: Option<&dyn Clock>) -> bool {
        let Ok(mut g) = self.inner.lock() else { return false; };
        if !g.dirty && !g.instance.is_dirty() {
            return false;
        }
        let _ = g.instance.render(clock);
        let new_children = g.instance.take_rendered();
        etui::widgets::node::reconcile_children(node.children_mut(), new_children);
        g.dirty = false;
        g.mounted = true;
        true
    }

    /// Unmounts (marks not mounted). Caller should remove node from tree.
    /// Disconnects active shared-value subscriptions.
    pub fn unmount(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.mounted = false;
            g.subscriptions.clear();
            g.waker = None;
        }
    }
}

/// Mount a component instance as a widget node. Returns (handle, node).
/// The node is a plain container whose children are the rendered component output.
/// Call `handle.sync(&mut node, clock)` before layout when `handle.is_dirty()` to apply live updates.
#[must_use]
pub fn mount_component(instance: ComponentInstance) -> (ComponentHandle, WidgetNode) {
    mount_component_with_clock(instance, None)
}

/// Mount a component instance as a widget node with an initial clock.
#[must_use]
pub fn mount_component_with_clock(instance: ComponentInstance, clock: Option<&dyn Clock>) -> (ComponentHandle, WidgetNode) {
    let handle = ComponentHandle::new(instance);
    let children = {
        let mut g = handle.inner.lock().unwrap();
        let _ = g.instance.render(clock);
        let c = g.instance.take_rendered();
        g.dirty = false;
        g.mounted = true;
        c
    };
    let mut node = WidgetNode::new(MountedComponentRoot { name: "component-host".into() });
    for c in children { node.push_child(c); }
    (handle, node)
}

/// Minimal container widget used as mounted component root.
pub struct MountedComponentRoot {
    name: String,
}

impl Widget for MountedComponentRoot {
    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, children: &mut [WidgetNode], constraints: Constraints) -> Size {
        let mut w: f32 = 0.0;
        let mut h: f32 = 0.0;
        for child in children.iter_mut() {
            let s = child.measure(_ctx, constraints);
            w = w.max(s.width);
            h = h.max(s.height);
        }
        if children.is_empty() { return constraints.min; }
        constraints.constrain(Size::new(w, h))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, children: &mut [WidgetNode], rect: Rect) {
        for child in children.iter_mut() { child.layout(ctx, rect); }
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _children: &[WidgetNode]) {}

    fn accessibility(&self, node: &mut etui::core::accessibility::AccessNode) {
        node.role = Role::Generic;
        node.label = Some(self.name.clone());
    }
}


struct MountedComponentsInner {
    items: Vec<(ComponentHandle, etui::core::id::WidgetId)>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for MountedComponentsInner {
    fn default() -> Self { Self { items: Vec::new(), waker: None } }
}

/// Registry of mounted components integrated with `Ui` layout.
#[derive(Clone, Default)]
pub struct MountedComponents {
    inner: Arc<Mutex<MountedComponentsInner>>,
}

impl MountedComponents {
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Mounts a component into `ui` root and tracks it for automatic sync.
    pub fn mount_into(&self, ui: &mut etui::Ui, instance: ComponentInstance) -> ComponentHandle {
        self.mount_into_with_clock(ui, instance, None)
    }

    /// Mounts a component into `ui` root and tracks it for automatic sync.
    pub fn mount_into_with_clock(&self, ui: &mut etui::Ui, instance: ComponentInstance, clock: Option<&dyn Clock>) -> ComponentHandle {
        let (handle, node) = mount_component_with_clock(instance, clock);
        let id = node.id();
        ui.tree_mut().root_mut().push_child(node);
        if let Ok(mut g) = self.inner.lock() {
            if let Some(w) = &g.waker { handle.set_waker_arc(w.clone()); }
            g.items.push((handle.clone(), id));
        }
        handle
    }

    /// Installs a pre-layout hook that auto-syncs dirty mounted components.
    pub fn install_auto_sync(&self, ui: &mut etui::Ui) {
        let registry = self.clone();
        ui.add_pre_layout_hook(move |tree| {
            registry.sync_tree(tree, None);
        });
    }

    /// Installs a pre-layout hook with a redraw waker for dirty notifications.
    pub fn install_auto_sync_with_waker<F>(&self, ui: &mut etui::Ui, waker: F)
    where F: Fn() + Send + Sync + 'static {
        let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(waker);
        // set waker on existing handles
        if let Ok(mut g) = self.inner.lock() {
            g.waker = Some(waker.clone());
            for (h, _) in g.items.iter() { h.set_waker_arc(waker.clone()); }
        }
        let registry = self.clone();
        ui.add_pre_layout_hook(move |tree| {
            registry.sync_tree(tree, None);
        });
    }

    /// Syncs dirty components in a widget tree. Returns true if any changed.
    pub fn sync_tree(&self, tree: &mut etui::widgets::WidgetTree, clock: Option<&dyn Clock>) -> bool {
        let items = self.inner.lock().map(|g| g.items.clone()).unwrap_or_default();
        let mut changed = false;
        let mut keep = Vec::with_capacity(items.len());
        for (handle, id) in items {
            if !handle.is_mounted() {
                // drop unmounted
                continue;
            }
            if handle.is_dirty() {
                if let Some(path) = tree.root().path_to(id) {
                    if let Some(node) = tree.root_mut().node_at_mut(&path) {
                        if handle.sync(node, clock) { changed = true; }
                    }
                }
            }
            keep.push((handle, id));
        }
        if let Ok(mut g) = self.inner.lock() { g.items = keep; }
        changed
    }

    /// Number of tracked mounted components.
    #[must_use]
    pub fn len(&self) -> usize { self.inner.lock().map(|g| g.items.len()).unwrap_or(0) }
    #[must_use]
    pub fn is_empty(&self) -> bool { self.len() == 0 }
}
