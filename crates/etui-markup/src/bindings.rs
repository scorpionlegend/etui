//! Binding values and callbacks for markup lowering.
//!
//! ETUI keeps state explicit: the host owns data and passes it into lowering.
//! Bindings resolve `@name` references in markup attributes.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// A value that can be referenced from markup as `@name`.
#[derive(Clone, Debug)]
pub enum BindingValue {
    String(String),
    Number(f32),
    Bool(bool),
    /// A list of scopes used by `<for each="..." in="@name">`.
    List(Vec<Bindings>),
    /// Nested object scope (accessed as `@name.field`).
    Object(Bindings),
    /// A shared mutable value owned by the host/application. Reads track the
    /// current version; updates bump it so component instances can detect changes.
    Shared(SharedValue),
}

impl BindingValue {
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
    #[must_use]
    pub fn as_str_owned(&self) -> Option<String> {
        match self.resolve_shared() { BindingValue::String(s) => Some(s), _ => None }
    }
    #[must_use]
    pub fn as_number(&self) -> Option<f32> {
        match self.resolve_shared() { BindingValue::Number(n) => Some(n), _ => None }
    }
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self.resolve_shared() { BindingValue::Bool(b) => Some(b), _ => None }
    }
    #[must_use]
    pub fn as_list(&self) -> Option<Vec<Bindings>> {
        match self.resolve_shared() { BindingValue::List(v) => Some(v), _ => None }
    }
    #[must_use]
    pub fn as_object(&self) -> Option<Bindings> {
        match self.resolve_shared() { BindingValue::Object(o) => Some(o), _ => None }
    }

    #[must_use]
    pub fn resolve_shared(&self) -> BindingValue {
        match self {
            Self::Shared(s) => s.get(),
            other => other.clone(),
        }
    }

    #[must_use]
    pub fn shared(value: BindingValue) -> Self {
        Self::Shared(SharedValue::new(value))
    }
}

impl From<&str> for BindingValue { fn from(v: &str) -> Self { Self::String(v.to_owned()) } }
impl From<String> for BindingValue { fn from(v: String) -> Self { Self::String(v) } }
impl From<f32> for BindingValue { fn from(v: f32) -> Self { Self::Number(v) } }
impl From<i32> for BindingValue { fn from(v: i32) -> Self { Self::Number(v as f32) } }
impl From<bool> for BindingValue { fn from(v: bool) -> Self { Self::Bool(v) } }

/// A shared mutable binding value.
#[derive(Clone, Debug)]
pub struct SharedValue {
    inner: Arc<SharedValueInner>,
}

type WakeFn = Arc<dyn Fn() + Send + Sync>;

/// Opaque subscription id for a shared-value waker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SubscriptionId(u64);

/// Handle that disconnects a shared-value subscription on drop.
#[derive(Debug)]
pub struct Subscription {
    inner: Arc<SharedValueInner>,
    id: SubscriptionId,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Ok(mut w) = self.inner.wakers.lock() {
            if let Some(slot) = w.iter_mut().find(|(id, _)| *id == self.id) {
                slot.1 = None;
            }
        }
    }
}

/// Typed callback payload.
#[derive(Clone, Debug, PartialEq)]
pub enum CallbackArg {
    None,
    Bool(bool),
    Number(f32),
    Text(String),
}

struct SharedValueInner {
    version: AtomicU64,
    value: Mutex<BindingValue>,
    wakers: Mutex<Vec<(SubscriptionId, Option<WakeFn>)>>,
    next_sub: AtomicU64,
}

impl std::fmt::Debug for SharedValueInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedValueInner")
            .field("version", &self.version.load(Ordering::Relaxed))
            .field("value", &self.value.lock().ok())
            .finish_non_exhaustive()
    }
}

impl SharedValue {
    #[must_use]
    pub fn new(value: BindingValue) -> Self {
        Self { inner: Arc::new(SharedValueInner { version: AtomicU64::new(1), value: Mutex::new(value), wakers: Mutex::new(Vec::new()), next_sub: AtomicU64::new(1) }) }
    }
    #[must_use]
    pub fn get(&self) -> BindingValue {
        self.inner.value.lock().unwrap_or_else(|e| e.into_inner()).clone().resolve_shared()
    }
    pub fn set(&self, value: BindingValue) {
        {
            let mut g = self.inner.value.lock().unwrap_or_else(|e| e.into_inner());
            if binding_eq(&g, &value) {
                return; // no redundant notifications
            }
            *g = value;
        }
        self.inner.version.fetch_add(1, Ordering::Relaxed);
        self.notify();
    }
    /// Sets value without equality check (used for forcing refresh).
    pub fn set_force(&self, value: BindingValue) {
        *self.inner.value.lock().unwrap_or_else(|e| e.into_inner()) = value;
        self.inner.version.fetch_add(1, Ordering::Relaxed);
        self.notify();
    }
    #[must_use]
    pub fn version(&self) -> u64 { self.inner.version.load(Ordering::Relaxed) }

    /// Registers a wake callback invoked when the value changes.
    /// Returns a subscription handle that disconnects on drop.
    pub fn subscribe(&self, wake: WakeFn) -> Subscription {
        let id = SubscriptionId(self.inner.next_sub.fetch_add(1, Ordering::Relaxed));
        if let Ok(mut w) = self.inner.wakers.lock() {
            // compact dead slots occasionally
            if w.len() > 16 && w.iter().any(|(_, f)| f.is_none()) {
                w.retain(|(_, f)| f.is_some());
            }
            w.push((id, Some(wake)));
        }
        Subscription { inner: self.inner.clone(), id }
    }

    /// Number of active subscriptions (for tests/diagnostics).
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.inner.wakers.lock().map(|w| w.iter().filter(|(_, f)| f.is_some()).count()).unwrap_or(0)
    }

    fn notify(&self) {
        let wakers: Vec<WakeFn> = self.inner.wakers.lock().map(|w| w.iter().filter_map(|(_, f)| f.clone()).collect()).unwrap_or_default();
        for w in wakers { w(); }
    }
}

fn binding_eq(a: &BindingValue, b: &BindingValue) -> bool {
    match (a.resolve_shared(), b.resolve_shared()) {
        (BindingValue::String(x), BindingValue::String(y)) => x == y,
        (BindingValue::Number(x), BindingValue::Number(y)) => (x - y).abs() < f32::EPSILON,
        (BindingValue::Bool(x), BindingValue::Bool(y)) => x == y,
        _ => false,
    }
}

/// Tracks which binding roots were read during lowering/rendering.
#[derive(Clone, Debug, Default)]
pub struct DependencyTracker {
    roots: Arc<Mutex<HashSet<String>>>,
}

impl DependencyTracker {
    #[must_use]
    pub fn new() -> Self { Self::default() }
    pub fn record(&self, root: &str) {
        if let Ok(mut g) = self.roots.lock() { g.insert(root.to_owned()); }
    }
    #[must_use]
    pub fn roots(&self) -> HashSet<String> {
        self.roots.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

type Callback = Arc<dyn Fn() + Send + Sync>;
type TypedCallback = Arc<dyn Fn(CallbackArg) + Send + Sync>;

/// Host-provided bindings used during lowering.
#[derive(Clone, Default)]
pub struct Bindings {
    values: HashMap<String, BindingValue>,
    callbacks: HashMap<String, Callback>,
    typed_callbacks: HashMap<String, TypedCallback>,
}

impl std::fmt::Debug for Bindings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bindings").field("values", &self.values).field("callbacks", &self.callbacks.keys().collect::<Vec<_>>()).field("typed_callbacks", &self.typed_callbacks.keys().collect::<Vec<_>>()).finish()
    }
}

impl Bindings {
    #[must_use]
    pub fn new() -> Self { Self::default() }

    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<BindingValue>) {
        self.values.insert(name.into(), value.into());
    }
    pub fn insert_shared(&mut self, name: impl Into<String>, value: SharedValue) {
        self.values.insert(name.into(), BindingValue::Shared(value));
    }
    pub fn insert_callback<F>(&mut self, name: impl Into<String>, cb: F)
    where F: Fn() + Send + Sync + 'static {
        self.callbacks.insert(name.into(), Arc::new(cb));
    }
    pub fn insert_callback_arc(&mut self, name: impl Into<String>, cb: Callback) {
        self.callbacks.insert(name.into(), cb);
    }

    pub fn insert_typed_callback<F>(&mut self, name: impl Into<String>, cb: F)
    where F: Fn(CallbackArg) + Send + Sync + 'static {
        self.typed_callbacks.insert(name.into(), Arc::new(cb));
    }

    #[must_use]
    pub fn get_typed_callback(&self, name: &str) -> Option<TypedCallback> {
        self.typed_callbacks.get(name).cloned()
    }

    pub fn emit(&self, name: &str, arg: CallbackArg) {
        if let Some(cb) = self.typed_callbacks.get(name) { cb(arg.clone()); }
        if matches!(arg, CallbackArg::None) {
            if let Some(cb) = self.callbacks.get(name) { cb(); }
        }
    }

    #[must_use]
    pub fn get(&self, path: &[String]) -> Option<BindingValue> {
        let (first, rest) = path.split_first()?;
        let mut cur = self.values.get(first)?.resolve_shared();
        for seg in rest {
            cur = match cur {
                BindingValue::Object(ref o) => o.get(&[seg.clone()])?,
                _ => return None,
            };
        }
        Some(cur)
    }

    /// Like `get` but preserves `SharedValue` identity for single-segment paths.
    #[must_use]
    pub fn get_raw(&self, path: &[String]) -> Option<BindingValue> {
        let (first, rest) = path.split_first()?;
        let raw = self.values.get(first)?.clone();
        if rest.is_empty() { return Some(raw); }
        let mut cur = raw.resolve_shared();
        for seg in rest {
            cur = match cur { BindingValue::Object(ref o) => o.get(&[seg.clone()])?, _ => return None };
        }
        Some(cur)
    }

    #[must_use]
    pub fn get_callback(&self, name: &str) -> Option<Callback> {
        self.callbacks.get(name).cloned()
    }

    /// Creates a child scope overlaying `overlay` over `self`.
    #[must_use]
    pub fn child(&self, overlay: &Bindings) -> Bindings {
        let mut merged = self.clone();
        for (k, v) in &overlay.values { merged.values.insert(k.clone(), v.clone()); }
        for (k, v) in &overlay.callbacks { merged.callbacks.insert(k.clone(), v.clone()); }
        for (k, v) in &overlay.typed_callbacks { merged.typed_callbacks.insert(k.clone(), v.clone()); }
        merged
    }

    #[must_use]
    pub fn contains(&self, name: &str) -> bool { self.values.contains_key(name) || self.callbacks.contains_key(name) }

    #[must_use]
    pub fn keys(&self) -> impl Iterator<Item = &String> { self.values.keys() }

    #[must_use]
    pub fn shared_entries(&self) -> Vec<(String, SharedValue)> {
        self.values.iter().filter_map(|(k,v)| match v { BindingValue::Shared(s) => Some((k.clone(), s.clone())), _ => None }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_value_updates_version() {
        let s = SharedValue::new(BindingValue::Number(1.0));
        let v1 = s.version();
        s.set(BindingValue::Number(2.0));
        assert!(s.version() > v1);
        assert_eq!(s.get().as_number(), Some(2.0));
    }

    #[test]
    fn bindings_resolve_shared() {
        let mut b = Bindings::new();
        let s = SharedValue::new(BindingValue::String("a".into()));
        b.insert_shared("name", s.clone());
        assert_eq!(b.get(&["name".into()]).unwrap().as_str_owned().as_deref(), Some("a"));
        s.set(BindingValue::String("b".into()));
        assert_eq!(b.get(&["name".into()]).unwrap().as_str_owned().as_deref(), Some("b"));
    }

    #[test]
    fn shared_subscription_drop_stops_notifications() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let shared = SharedValue::new(BindingValue::Number(1.0));
        let hits = Arc::new(AtomicUsize::new(0));
        let hits2 = hits.clone();
        let sub = shared.subscribe(Arc::new(move || { hits2.fetch_add(1, Ordering::Relaxed); }));
        assert_eq!(shared.subscriber_count(), 1);
        shared.set(BindingValue::Number(2.0));
        assert_eq!(hits.load(Ordering::Relaxed), 1);
        drop(sub);
        assert_eq!(shared.subscriber_count(), 0);
        shared.set(BindingValue::Number(3.0));
        assert_eq!(hits.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn shared_subscription_multiple_independent() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let shared = SharedValue::new(BindingValue::Bool(false));
        let a = Arc::new(AtomicUsize::new(0));
        let b = Arc::new(AtomicUsize::new(0));
        let a2 = a.clone();
        let b2 = b.clone();
        let sub_a = shared.subscribe(Arc::new(move || { a2.fetch_add(1, Ordering::Relaxed); }));
        let sub_b = shared.subscribe(Arc::new(move || { b2.fetch_add(1, Ordering::Relaxed); }));
        assert_eq!(shared.subscriber_count(), 2);
        shared.set(BindingValue::Bool(true));
        assert_eq!(a.load(Ordering::Relaxed), 1);
        assert_eq!(b.load(Ordering::Relaxed), 1);
        drop(sub_a);
        assert_eq!(shared.subscriber_count(), 1);
        shared.set(BindingValue::Bool(false));
        assert_eq!(a.load(Ordering::Relaxed), 1);
        assert_eq!(b.load(Ordering::Relaxed), 2);
        drop(sub_b);
        assert_eq!(shared.subscriber_count(), 0);
    }

    #[test]
    fn shared_set_skips_redundant_but_set_force_notifies() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let shared = SharedValue::new(BindingValue::Number(1.0));
        let hits = Arc::new(AtomicUsize::new(0));
        let hits2 = hits.clone();
        let _sub = shared.subscribe(Arc::new(move || { hits2.fetch_add(1, Ordering::Relaxed); }));
        shared.set(BindingValue::Number(1.0));
        assert_eq!(hits.load(Ordering::Relaxed), 0);
        shared.set_force(BindingValue::Number(1.0));
        assert_eq!(hits.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn shared_subscription_repeated_subscribe_drop_no_accumulation() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let shared = SharedValue::new(BindingValue::Number(0.0));
        let hits = Arc::new(AtomicUsize::new(0));
        for i in 0..30 {
            let hits2 = hits.clone();
            let sub = shared.subscribe(Arc::new(move || { hits2.fetch_add(1, Ordering::Relaxed); }));
            shared.set(BindingValue::Number(i as f32 + 1.0));
            drop(sub);
        }
        assert_eq!(shared.subscriber_count(), 0);
        assert_eq!(hits.load(Ordering::Relaxed), 30);
        shared.set(BindingValue::Number(999.0));
        assert_eq!(hits.load(Ordering::Relaxed), 30);
    }

    #[test]
    fn shared_dead_slot_compaction() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let shared = SharedValue::new(BindingValue::Number(0.0));
        let mut subs = Vec::new();
        for _ in 0..20 {
            let hits = Arc::new(AtomicUsize::new(0));
            let hits2 = hits.clone();
            subs.push(shared.subscribe(Arc::new(move || { hits2.fetch_add(1, Ordering::Relaxed); })));
        }
        assert_eq!(shared.subscriber_count(), 20);
        // drop half
        subs.truncate(10);
        // next subscribe triggers compaction path opportunistically
        let _sub = shared.subscribe(Arc::new(|| {}));
        assert_eq!(shared.subscriber_count(), 11);
    }
}
