//! The `.etui` markup frontend for ETUI.
//!
//! This crate holds the syntax tree, parser and diagnostics for `.etui`, an
//! XML/HTML-inspired declarative format. It is optional: `etui` never
//! depends on it.
//!
//! ```
//! use etui_markup::parse;
//!
//! let result = parse(r#"<column spacing="8"><label text="Hi" /></column>"#);
//! assert!(result.is_ok());
//! let column = result.document.element("column").expect("column");
//! assert_eq!(column.string("spacing"), Some("8"));
//! assert_eq!(column.elements().count(), 1);
//! ```

#![forbid(unsafe_code)]

pub mod ast;
pub mod bindings;
pub mod components;
pub mod runtime;
pub mod lower;
pub mod parser;
pub mod registry;
pub mod span;

pub use ast::{Attribute, AttributeValue, BindingRef, Comment, Document, Element, Node, Text};
pub use bindings::{BindingValue, Bindings, CallbackArg, DependencyTracker, SharedValue};
pub use components::{ComponentDef, ComponentLibrary, PropertyDef, StateDefMeta, TransitionMeta};
pub use runtime::{ComponentContext, ComponentHandle, ComponentInstance, CustomComponentRegistry, MountedComponentRoot, MountedComponents, mount_component, mount_component_with_clock};
pub use lower::{LowerOptions, LowerResult, lower, lower_element_with_options, lower_with_bindings, parse_color};
pub use parser::{Error, ParseResult, parse};
pub use registry::{
    AttributeDef, ChildPolicy, ElementDef, Registry, ValueKind, kebab_case,
};
pub use span::Span;
