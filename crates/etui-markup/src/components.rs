//! Reusable markup component helpers.

use std::collections::HashMap;

use crate::ast::{Document, Element, Node};
use crate::registry::kebab_case;

/// A named component definition (`<component name="...">`).
#[derive(Clone, Debug)]
pub struct ComponentDef {
    pub name: String,
    pub element: Element,
}

/// A library of reusable markup components.
#[derive(Clone, Debug, Default)]
pub struct ComponentLibrary {
    defs: HashMap<String, ComponentDef>,
}

impl ComponentLibrary {
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Collects `<component name="...">` definitions from a document.
    #[must_use]
    pub fn from_document(document: &Document) -> Self {
        let mut lib = Self::new();
        for node in &document.nodes {
            if let Node::Element(el) = node {
                if kebab_case(&el.name) == "component" {
                    if let Some(name) = el.string("name") {
                        let name = kebab_case(&name);
                        lib.defs.insert(name.clone(), ComponentDef { name, element: el.clone() });
                    }
                }
            }
        }
        lib
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ComponentDef> {
        self.defs.get(&kebab_case(name))
    }

    #[must_use]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.defs.keys().map(|s| s.as_str())
    }
}
