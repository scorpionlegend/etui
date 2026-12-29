//! Reusable markup component helpers.

use std::collections::HashMap;

use crate::ast::{Document, Element, Node};
use crate::registry::kebab_case;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyDef {
    pub name: String,
    pub default_value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateDefMeta {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionMeta {
    pub from: Option<String>,
    pub to: Option<String>,
}

/// A named component definition (`<component name="...">`).
#[derive(Clone, Debug)]
pub struct ComponentDef {
    pub name: String,
    pub element: Element,
    pub properties: Vec<PropertyDef>,
    pub states: Vec<StateDefMeta>,
    pub transitions: Vec<TransitionMeta>,
}

impl ComponentDef {
    #[must_use]
    pub fn from_element(name: String, element: Element) -> Self {
        let mut properties = Vec::new();
        let mut states = Vec::new();
        let mut transitions = Vec::new();
        for child in &element.children {
            let Node::Element(el) = child else { continue; };
            match kebab_case(&el.name).as_str() {
                "property" | "prop" => {
                    if let Some(pname) = el.string("name") {
                        properties.push(PropertyDef { name: pname.to_string(), default_value: el.string("default").or_else(|| el.string("value")).map(|s| s.to_string()) });
                    }
                }
                "state" => {
                    if let Some(sname) = el.string("name") { states.push(StateDefMeta { name: sname.to_string() }); }
                }
                "states" => {
                    for s in &el.children {
                        if let Node::Element(se) = s {
                            if kebab_case(&se.name) == "state" {
                                if let Some(sname) = se.string("name") { states.push(StateDefMeta { name: sname.to_string() }); }
                            }
                        }
                    }
                }
                "transition" => {
                    transitions.push(TransitionMeta { from: el.string("from").map(|s| s.to_string()), to: el.string("to").map(|s| s.to_string()) });
                }
                _ => {}
            }
        }
        Self { name, element, properties, states, transitions }
    }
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
                        lib.defs.insert(name.clone(), ComponentDef::from_element(name, el.clone()));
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

    /// Merges another library into this one (other wins on conflicts).
    pub fn merge(&mut self, other: ComponentLibrary) {
        for (k,v) in other.defs { self.defs.insert(k, v); }
    }

    /// Registers a component definition.
    pub fn insert(&mut self, def: ComponentDef) {
        self.defs.insert(def.name.clone(), def);
    }

    /// Loads component definitions from markup source.
    pub fn from_source(source: &str) -> Result<Self, crate::parser::ParseResult> {
        let parsed = crate::parse(source);
        if !parsed.errors.is_empty() { return Err(parsed); }
        Ok(Self::from_document(&parsed.document))
    }

    /// Loads components from source and resolves `<import src="..."/>` nodes using `resolver`.
    /// The resolver returns markup source for a given src.
    pub fn from_source_with_imports<F>(source: &str, mut resolver: F) -> Result<Self, String>
    where F: FnMut(&str) -> Result<String, String> {
        let parsed = crate::parse(source);
        if !parsed.errors.is_empty() {
            return Err(parsed.errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("; "));
        }
        let mut lib = Self::from_document(&parsed.document);
        // walk top-level import elements
        fn collect_imports(nodes: &[crate::ast::Node], out: &mut Vec<String>) {
            for n in nodes {
                if let crate::ast::Node::Element(el) = n {
                    if crate::registry::kebab_case(&el.name) == "import" {
                        if let Some(src) = el.string("src") { out.push(src.to_string()); }
                    }
                    collect_imports(&el.children, out);
                }
            }
        }
        let mut imports = Vec::new();
        collect_imports(&parsed.document.nodes, &mut imports);
        for src in imports {
            let imported_src = resolver(&src)?;
            let imported = Self::from_source_with_imports(&imported_src, &mut resolver)?;
            lib.merge(imported);
        }
        Ok(lib)
    }
}
