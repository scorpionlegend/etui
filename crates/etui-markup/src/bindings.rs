//! Binding values and callbacks for markup lowering.
//!
//! ETUI keeps state explicit: the host owns data and passes it into lowering.
//! Bindings resolve `@name` references in markup attributes.

use std::collections::HashMap;
use std::sync::Arc;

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
}

impl BindingValue {
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self { Self::String(s) => Some(s), _ => None }
    }
    #[must_use]
    pub fn as_number(&self) -> Option<f32> {
        match self { Self::Number(n) => Some(*n), _ => None }
    }
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self { Self::Bool(b) => Some(*b), _ => None }
    }
    #[must_use]
    pub fn as_list(&self) -> Option<&[Bindings]> {
        match self { Self::List(v) => Some(v), _ => None }
    }
    #[must_use]
    pub fn as_object(&self) -> Option<&Bindings> {
        match self { Self::Object(o) => Some(o), _ => None }
    }
}

impl From<&str> for BindingValue {
    fn from(value: &str) -> Self { Self::String(value.to_owned()) }
}
impl From<String> for BindingValue {
    fn from(value: String) -> Self { Self::String(value) }
}
impl From<f32> for BindingValue {
    fn from(value: f32) -> Self { Self::Number(value) }
}
impl From<i32> for BindingValue {
    fn from(value: i32) -> Self { Self::Number(value as f32) }
}
impl From<usize> for BindingValue {
    fn from(value: usize) -> Self { Self::Number(value as f32) }
}
impl From<bool> for BindingValue {
    fn from(value: bool) -> Self { Self::Bool(value) }
}

/// Named values and callbacks available during lowering.
#[derive(Clone, Default)]
pub struct Bindings {
    values: HashMap<String, BindingValue>,
    callbacks: HashMap<String, Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for Bindings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bindings")
            .field("values", &self.values)
            .field("callbacks", &self.callbacks.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl Bindings {
    #[must_use]
    pub fn new() -> Self { Self::default() }

    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl Into<BindingValue>) -> Self {
        self.values.insert(name.into(), value.into());
        self
    }

    #[must_use]
    pub fn with_callback(mut self, name: impl Into<String>, callback: impl Fn() + Send + Sync + 'static) -> Self {
        self.callbacks.insert(name.into(), Arc::new(callback));
        self
    }

    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<BindingValue>) {
        self.values.insert(name.into(), value.into());
    }

    pub fn insert_callback(&mut self, name: impl Into<String>, callback: impl Fn() + Send + Sync + 'static) {
        self.callbacks.insert(name.into(), Arc::new(callback));
    }

    #[must_use]
    pub fn get(&self, path: &[String]) -> Option<&BindingValue> {
        let (first, rest) = path.split_first()?;
        let mut current = self.values.get(first)?;
        for seg in rest {
            match current {
                BindingValue::Object(obj) => { current = obj.values.get(seg)?; }
                _ => return None,
            }
        }
        Some(current)
    }

    #[must_use]
    pub fn get_callback(&self, name: &str) -> Option<Arc<dyn Fn() + Send + Sync>> {
        self.callbacks.get(name).cloned()
    }

    /// Returns a child scope overlaid with `overlay` values/callbacks.
    #[must_use]
    pub fn child(&self, overlay: &Bindings) -> Bindings {
        let mut merged = self.clone();
        for (k, v) in &overlay.values { merged.values.insert(k.clone(), v.clone()); }
        for (k, v) in &overlay.callbacks { merged.callbacks.insert(k.clone(), v.clone()); }
        merged
    }
}
