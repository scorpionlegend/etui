//! Lowering the `.etui` AST into the same [`WidgetNode`] tree that Rust code builds.
//!
//! The registry defines the vocabulary. Lowering checks element and attribute
//! names, value kinds, required attributes and child policies, then constructs
//! the corresponding widgets. Every problem is reported as an [`Error`] with a
//! source span; valid elements are still lowered.
//!
//! ```
//! use etui_markup::{Registry, parse};
//!
//! let result = parse(r#"<column spacing="8"><label text="Hi" /></column>"#);
//! let lowered = etui_markup::lower(&result.document, &Registry::builtin());
//! assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
//! assert_eq!(lowered.roots.len(), 1);
//! assert_eq!(lowered.roots[0].children().len(), 1);
//! ```

use etui::core::color::Color;
use etui::core::geometry::{Edges, Size};
use etui::render::command::{ImageFit, ImageId};
use etui::widgets::{
    Align, AlignItems, Button, Checkbox, CodeEditor, Column, ComboBox, ContextMenu, Dialog, Flex, FlexDirection, FormField, Image, Justify,
    Label, List, MediaPlaceholder, Menu, MenuBar, MenuItem, NavRail, Overlay, Panel, Popup, ProgressBar, Row, ScrollDirection,
    ScrollView, Separator, SizedBox, Slider, SpinBox, Spinner, SplitPane, Stack, Table, Tabs, TextArea, TextInput, Toolbar, Tooltip, Tree, TreeNode,
    WidgetNode,
};

use crate::ast::{Attribute, AttributeValue, Document, Element, Node};
use crate::bindings::{BindingValue, Bindings};
use crate::parser::Error;
use crate::registry::{Registry, ValueKind, kebab_case};

/// The result of lowering: any successfully built roots plus diagnostics.
#[derive(Default)]
pub struct LowerResult {
    /// Top-level widget nodes in source order.
    pub roots: Vec<WidgetNode>,
    /// Diagnostics for invalid elements or attributes.
    pub errors: Vec<Error>,
}

/// Options for lowering a component/element tree.
pub struct LowerOptions<'a> {
    pub registry: &'a Registry,
    pub components: &'a crate::components::ComponentLibrary,
    pub customs: Option<&'a crate::runtime::CustomComponentRegistry>,
    pub bindings: Option<&'a Bindings>,
    pub dependency_tracker: Option<&'a crate::bindings::DependencyTracker>,
    pub slot_children: Option<Vec<WidgetNode>>,
}

/// Lowers a single element (typically a component definition root) with options.
#[must_use]
pub fn lower_element_with_options(element: &Element, options: LowerOptions<'_>) -> LowerResult {
    // Build component map from library
    let mut components = std::collections::HashMap::new();
    // include all known components by name
    // ComponentLibrary doesn't expose defs; we collect by trying names from document is not possible here.
    // We'll use a simple approach: store defs in library and access via getter by scanning names from element tree is not needed;
    // instead, Lowerer already checks components map; we'll populate by probing library names.
    // As a fallback, also include self if it's a component.
    let mut lowerer = Lowerer {
        registry: options.registry,
        errors: Vec::new(),
        bindings: options.bindings,
        components,
        slot_children: options.slot_children,
        dep_tracker: options.dependency_tracker.cloned(),
        customs: options.customs,
    };
    // seed component map from library names by looking up
    for name in options.components.names() {
        if let Some(def) = options.components.get(name) {
            lowerer.components.insert(name.to_string(), def.element.clone());
        }
    }
    let mut roots = Vec::new();
    for node in &element.children {
        if let Node::Element(child) = node {
            let cname = kebab_case(&child.name);
            if matches!(cname.as_str(), "prop"|"property"|"states"|"state"|"transition") { continue; }
            lowerer.lower_element_into(child, &mut roots);
        }
    }
    LowerResult { roots, errors: lowerer.errors }
}

impl LowerResult {
    /// Whether lowering produced no diagnostics.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Lowers every top-level element of `document` to a widget.
#[must_use]
pub fn lower(document: &Document, registry: &Registry) -> LowerResult {
    lower_impl(document, registry, None)
}

/// Lowers every top-level element of `document` using host-provided bindings.
///
/// Bindings resolve `@name` references in attributes, provide callback handlers
/// (e.g. `on-press="@save"`), and supply lists for `<for each="..." in="@...">`.
#[must_use]
pub fn lower_with_bindings(document: &Document, registry: &Registry, bindings: &Bindings) -> LowerResult {
    lower_impl(document, registry, Some(bindings))
}

fn lower_impl(document: &Document, registry: &Registry, bindings: Option<&Bindings>) -> LowerResult {
    let mut components = std::collections::HashMap::new();
    for node in &document.nodes {
        if let Node::Element(el) = node {
            if kebab_case(&el.name) == "component" {
                if let Some(name) = el.string("name") {
                    components.insert(kebab_case(&name), el.clone());
                }
            }
        }
    }
    let mut lowerer = Lowerer {
        registry,
        errors: Vec::new(),
        bindings,
        components,
        slot_children: None,
        dep_tracker: None,
        customs: None,
    };
    let mut roots = Vec::new();
    for node in &document.nodes {
        match node {
            Node::Element(element) => {
                if kebab_case(&element.name) == "component" { continue; }
                lowerer.lower_element_into(element, &mut roots);
            }
            Node::Text(text) => lowerer.error(
                "text is only allowed inside elements",
                text.span,
            ),
            Node::Comment(_) => {}
        }
    }
    LowerResult {
        roots,
        errors: lowerer.errors,
    }
}

/// Parses a color: `#rgb`, `#rrggbb`, `#rrggbbaa` or a common name.
#[must_use]
pub fn parse_color(text: &str) -> Option<Color> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let channel = |range: std::ops::Range<usize>| {
            u8::from_str_radix(hex.get(range)?, 16).ok()
        };
        return match hex.len() {
            3 | 4 => {
                let digit = |index: usize| {
                    let value = u8::from_str_radix(hex.get(index..index + 1)?, 16).ok()?;
                    Some(value * 17)
                };
                let alpha = if hex.len() == 4 { digit(3)? } else { 255 };
                Some(Color::rgba(digit(0)?, digit(1)?, digit(2)?, alpha))
            }
            6 => Some(Color::rgb(channel(0..2)?, channel(2..4)?, channel(4..6)?)),
            8 => Some(Color::rgba(
                channel(0..2)?,
                channel(2..4)?,
                channel(4..6)?,
                channel(6..8)?,
            )),
            _ => None,
        };
    }
    Some(match text.to_ascii_lowercase().as_str() {
        "white" => Color::WHITE,
        "black" => Color::BLACK,
        "red" => Color::rgb(220, 38, 38),
        "green" => Color::rgb(22, 163, 74),
        "blue" => Color::rgb(37, 99, 235),
        "yellow" => Color::rgb(253, 224, 71),
        "gray" | "grey" => Color::rgb(107, 114, 128),
        "transparent" => Color::TRANSPARENT,
        _ => return None,
    })
}

struct Lowerer<'a> {
    registry: &'a Registry,
    errors: Vec<Error>,
    bindings: Option<&'a Bindings>,
    components: std::collections::HashMap<String, Element>,
    slot_children: Option<Vec<WidgetNode>>,
    dep_tracker: Option<crate::bindings::DependencyTracker>,
    customs: Option<&'a crate::runtime::CustomComponentRegistry>,
}

impl<'a> Lowerer<'a> {
    fn error(&mut self, message: impl Into<String>, span: crate::Span) {
        self.errors.push(Error::new(message, span));
    }


    fn lower_element_into(&mut self, element: &Element, out: &mut Vec<WidgetNode>) {
        let name = kebab_case(&element.name);

        // Structural/control-flow elements.
        if name == "if" {
            self.lower_if(element, out);
            return;
        }
        if name == "for" {
            self.lower_for(element, out);
            return;
        }
        if name == "let" || name == "states" || name == "state" || name == "transition" || name == "property" || name == "prop" {
            // Declarative metadata / local declarations handled by component/state passes.
            return;
        }

        // Visibility condition.
        if let Some(attr) = attribute(element, "visible") {
            match self.boolean_attr(attr, element, "visible") {
                Some(false) => return,
                Some(true) => {}
                None => {} // diagnostic already emitted
            }
        }
        if let Some(attr) = attribute(element, "when") {
            match self.boolean_attr(attr, element, "when") {
                Some(false) => return,
                Some(true) => {}
                None => {}
            }
        }

        if name == "slot" {
            if let Some(slot) = self.slot_children.take() {
                out.extend(slot);
            }
            return;
        }

        let Some(definition) = self.registry.element(&name) else {
            if let Some(def) = self.components.get(&name).cloned() {
                self.lower_component_instance(&def, element, out);
                return;
            }
            if let Some(customs) = self.customs {
                if let Some(builder) = customs.get(&name) {
                    // build prop bindings
                    let mut props = Bindings::new();
                    for attr in &element.attributes {
                        let an = kebab_case(&attr.name);
                        let Some(value) = &attr.value else { continue; };
                        match value {
                            AttributeValue::String(s) => {
                                if let Some(b) = crate::ast::BindingRef::parse(s) {
                                    if let Some(v) = self.resolve_binding(&b) { props.insert(an.clone(), v); }
                                } else { props.insert(an, s.clone()); }
                            }
                            AttributeValue::Number(n) => { props.insert(an, *n); }
                            AttributeValue::Boolean(b) => { props.insert(an, *b); }
                            AttributeValue::Binding(b) => { if let Some(v) = self.resolve_binding(b) { props.insert(an, v); } }
                        }
                    }
                    let children = self.lower_children(element);
                    if let Some(node) = builder(&crate::runtime::ComponentContext { name: name.clone(), props, children }) {
                        out.push(node);
                    }
                    return;
                }
            }
            self.error(
                format!("unknown element `{}`", element.name),
                element.name_span,
            );
            return;
        };

        // Attribute names must exist in the registry (allow common control attrs).
        for attribute in &element.attributes {
            let attribute_name = kebab_case(&attribute.name);
            if matches!(attribute_name.as_str(), "visible" | "when" | "on-press" | "on-click" | "key") || attribute_name.starts_with("bind-") {
                continue;
            }
            match definition.attribute_named(&attribute_name) {
                Some(expected) => {
                    if let Some(value) = &attribute.value
                        && !accepts(expected.kind, value)
                    {
                        // Allow binding refs when we have a binding context; they'll be validated at resolve time.
                        let binding_ok = matches!(value, AttributeValue::Binding(_)) && self.bindings.is_some();
                        let quoted_binding_ok = self.bindings.is_some()
                            && matches!(value, AttributeValue::String(s) if crate::ast::BindingRef::parse(s).is_some());
                        if !binding_ok && !quoted_binding_ok {
                            self.error(
                                format!(
                                    "attribute `{attribute_name}` on `{name}` expects {}, got {value:?}",
                                    kind_name(expected.kind)
                                ),
                                attribute.span,
                            );
                        }
                    }
                }
                None => self.error(
                    format!("unknown attribute `{attribute_name}` on `{name}`"),
                    attribute.name_span,
                ),
            }
        }
        for expected in &definition.attributes {
            if expected.required && attribute(element, expected.name).is_none() {
                self.error(
                    format!("missing required attribute `{}` on `{name}`", expected.name),
                    element.name_span,
                );
            }
        }

        // Child policy.
        let has_elements = element.elements().next().is_some();
        let has_text = element
            .children
            .iter()
            .any(|node| matches!(node, Node::Text(text) if !text.text.trim().is_empty()));
        if has_elements && !definition.children.allows_elements() {
            self.error(
                format!("`{name}` does not accept child elements"),
                element.span,
            );
        }
        if has_text && !definition.children.allows_text() {
            self.error(format!("`{name}` does not accept text content"), element.span);
        }

        let children = self.lower_children(element);
        if let Some(mut widget) = self.build(element, &name, children) {
            if let Some(key) = self.string(element, "key") {
                if out.iter().any(|n| n.key() == Some(key.as_str())) {
                    self.error(format!("duplicate key `{key}` in sibling elements"), element.name_span);
                }
                widget.set_key(key);
            }
            out.push(widget);
        }
    }

    fn lower_children(&mut self, element: &Element) -> Vec<WidgetNode> {
        let mut children = Vec::new();
        for node in &element.children {
            if let Node::Element(child) = node {
                self.lower_element_into(child, &mut children);
            }
        }
        children
    }

    fn lower_if(&mut self, element: &Element, out: &mut Vec<WidgetNode>) {
        let cond = attribute(element, "when")
            .and_then(|a| self.boolean_attr(a, element, "when"))
            .unwrap_or(false);
        if cond {
            for node in &element.children {
                if let Node::Element(child) = node {
                    self.lower_element_into(child, out);
                }
            }
        } else {
            // else branch: <else> child
            for node in &element.children {
                if let Node::Element(child) = node && kebab_case(&child.name) == "else" {
                    for n in &child.children {
                        if let Node::Element(c) = n { self.lower_element_into(c, out); }
                    }
                }
            }
        }
    }

    fn lower_component_instance(&mut self, def: &Element, instance: &Element, out: &mut Vec<WidgetNode>) {
        let start_len = out.len();
        let instance_key = self.string(instance, "key");
        let mut overlay = Bindings::new();
        for attr in &instance.attributes {
            let name = kebab_case(&attr.name);
            let Some(value) = &attr.value else { continue; };
            match value {
                AttributeValue::String(s) => {
                    if let Some(b) = crate::ast::BindingRef::parse(s) {
                        if let Some(v) = self.resolve_binding_raw(&b) { overlay.insert(name.clone(), v); }
                        if let Some(cb) = self.resolve_callback(&b.path.join(".")) {
                            let cb2 = cb.clone();
                            overlay.insert_callback(name.clone(), move || cb2());
                        }
                    } else {
                        overlay.insert(name.clone(), s.clone());
                    }
                }
                AttributeValue::Number(n) => { overlay.insert(name.clone(), *n); }
                AttributeValue::Boolean(b) => { overlay.insert(name.clone(), *b); }
                AttributeValue::Binding(b) => {
                    if let Some(v) = self.resolve_binding_raw(b) { overlay.insert(name.clone(), v); }
                    if let Some(cb) = self.resolve_callback(&b.path.join(".")) {
                        let cb2 = cb.clone();
                        overlay.insert_callback(name.clone(), move || cb2());
                    }
                }
            }
        }
        // defaults from <prop name="..." default="..."/>
        for node in &def.children {
            if let Node::Element(child) = node {
                if matches!(kebab_case(&child.name).as_str(), "prop" | "property") {
                    if let Some(pname) = child.string("name") {
                        let pname = kebab_case(&pname);
                        if self.bindings.and_then(|b| b.get(&[pname.clone()])).is_none() && overlay.get(&[pname.clone()]).is_none() {
                            if let Some(dv) = child.attribute("default").and_then(|a| a.value.clone()) {
                                match dv {
                                    AttributeValue::String(s) => overlay.insert(pname, s),
                                    AttributeValue::Number(n) => overlay.insert(pname, n),
                                    AttributeValue::Boolean(b) => overlay.insert(pname, b),
                                    AttributeValue::Binding(_) => {}
                                }
                            }
                        }
                    }
                }
            }
        }

        // Lower slot children from instance body.
        let slot_children = {
            let mut slot = Vec::new();
            for node in &instance.children {
                if let Node::Element(child) = node {
                    self.lower_element_into(child, &mut slot);
                }
            }
            slot
        };

        let merged = match self.bindings { Some(base) => base.child(&overlay), None => overlay };
        let mut inner = Lowerer {
            registry: self.registry,
            errors: Vec::new(),
            bindings: Some(&merged),
            components: self.components.clone(),
            slot_children: Some(slot_children),
            dep_tracker: self.dep_tracker.clone(),
            customs: self.customs,
        };
        for node in &def.children {
            if let Node::Element(child) = node {
                let cname = kebab_case(&child.name);
                if cname == "prop" || cname == "property" || cname == "states" || cname == "state" || cname == "transition" { continue; }
                inner.lower_element_into(child, out);
            }
        }
        self.errors.extend(inner.errors);
        if let Some(key) = instance_key {
            if out[..start_len].iter().any(|n| n.key() == Some(key.as_str())) {
                self.error(format!("duplicate key `{key}` in sibling elements"), instance.name_span);
            }
            if let Some(node) = out.get_mut(start_len) {
                node.set_key(key);
            }
        }
    }

    fn lower_for(&mut self, element: &Element, out: &mut Vec<WidgetNode>) {
        let Some(each_attr) = attribute(element, "each") else {
            self.error("`<for>` requires an `each` attribute", element.name_span);
            return;
        };
        let Some(in_attr) = attribute(element, "in") else {
            self.error("`<for>` requires an `in` attribute", element.name_span);
            return;
        };
        let each = match &each_attr.value {
            Some(AttributeValue::String(s)) => s.clone(),
            _ => { self.error("`each` must be a string name", each_attr.span); return; }
        };
        let index_name = attribute(element, "index").and_then(|a| match &a.value {
            Some(AttributeValue::String(s)) => Some(s.clone()),
            _ => None,
        });
        let list = match &in_attr.value {
            Some(AttributeValue::Binding(b)) => self.resolve_binding(b),
            Some(AttributeValue::String(s)) => crate::ast::BindingRef::parse(s).as_ref().and_then(|b| self.resolve_binding(b)),
            _ => { self.error("`in` must be a binding reference like @items", in_attr.span); return; }
        };
        let Some(BindingValue::List(items)) = list else {
            self.error("`in` binding must resolve to a list", in_attr.span);
            return;
        };
        let items = items.clone();
        for (i, item_scope) in items.iter().enumerate() {
            let mut overlay = Bindings::new();
            // expose as @each.field and also merge fields directly for convenience (@field)
            overlay.insert(each.clone(), BindingValue::Object(item_scope.clone()));
            let merged_item = match self.bindings {
                Some(base) => base.child(item_scope),
                None => item_scope.clone(),
            };
            // direct fields from item scope
            overlay = merged_item.child(&overlay);
            if let Some(idx_name) = &index_name {
                overlay.insert(idx_name.clone(), i as f32);
            }
            let merged = match self.bindings {
                Some(base) => base.child(&overlay),
                None => overlay,
            };
            let mut inner = Lowerer { registry: self.registry, errors: Vec::new(), bindings: Some(&merged), components: self.components.clone(), slot_children: None, dep_tracker: self.dep_tracker.clone(), customs: self.customs };
            for node in &element.children {
                if let Node::Element(child) = node {
                    inner.lower_element_into(child, out);
                }
            }
            self.errors.extend(inner.errors);
        }
    }

    fn resolve_binding(&self, binding: &crate::ast::BindingRef) -> Option<BindingValue> {
        if let Some(dep) = &self.dep_tracker {
            if let Some(first) = binding.path.first() { dep.record(first); }
        }
        self.bindings?.get(&binding.path)
    }

    fn resolve_binding_raw(&self, binding: &crate::ast::BindingRef) -> Option<BindingValue> {
        if let Some(dep) = &self.dep_tracker {
            if let Some(first) = binding.path.first() { dep.record(first); }
        }
        self.bindings?.get_raw(&binding.path)
    }

    fn resolve_callback(&self, name: &str) -> Option<std::sync::Arc<dyn Fn() + Send + Sync>> {
        if let Some(dep) = &self.dep_tracker { dep.record(name); }
        self.bindings?.get_callback(name)
    }

    fn resolve_shared_binding(&self, binding: &crate::ast::BindingRef) -> Option<crate::bindings::SharedValue> {
        if let Some(dep) = &self.dep_tracker { if let Some(first) = binding.path.first() { dep.record(first); } }
        match self.bindings?.get_raw(&binding.path)? {
            BindingValue::Shared(s) => Some(s),
            other => Some(crate::bindings::SharedValue::new(other)),
        }
    }

    fn binding_ref_from_attr(&self, element: &Element, name: &str) -> Option<crate::ast::BindingRef> {
        let attr = attribute(element, name)?;
        match &attr.value {
            Some(AttributeValue::Binding(b)) => Some(b.clone()),
            Some(AttributeValue::String(s)) => crate::ast::BindingRef::parse(s),
            _ => None,
        }
    }

    fn build(
        &mut self,
        element: &Element,
        name: &str,
        children: Vec<WidgetNode>,
    ) -> Option<WidgetNode> {
        let widget: WidgetNode = match name {
            "window" | "panel" => {
                let mut panel = Panel::new();
                if let Some(padding) = self.number(element, "padding") {
                    panel = panel.padding(Edges::all(padding));
                }
                if let Some(background) = self.color(element, "background") {
                    panel = panel.background(background);
                }
                if let Some(border) = self.color(element, "border") {
                    panel = panel.border(etui::widgets::Border::new(1.0, border));
                }
                if let Some(radius) = self.number(element, "radius") {
                    panel = panel.radius(radius);
                }
                with_children(WidgetNode::new(panel), children)
            }
            "column" => {
                let spacing = self.number(element, "spacing").unwrap_or(0.0);
                let mut column = Column::new(spacing);
                if let Some(align) = self.align(element, "align") {
                    column = column.align(align);
                }
                with_children(WidgetNode::new(column), children)
            }
            "row" => {
                let spacing = self.number(element, "spacing").unwrap_or(0.0);
                let mut row = Row::new(spacing);
                if let Some(align) = self.align(element, "align") {
                    row = row.align(align);
                }
                with_children(WidgetNode::new(row), children)
            }
            "stack" => with_children(WidgetNode::new(Stack::new()), children),
            "sized-box" => {
                let width = self.number(element, "width");
                let height = self.number(element, "height");
                let sized = match (width, height) {
                    (Some(width), Some(height)) => SizedBox::new(Size::new(width, height)),
                    (Some(width), None) => SizedBox::width(width),
                    (None, Some(height)) => SizedBox::height(height),
                    (None, None) => SizedBox::default(),
                };
                with_children(WidgetNode::new(sized), children)
            }
            "flex" => {
                let direction = match self.string(element, "direction").as_deref() {
                    Some("column") => FlexDirection::Column,
                    _ => FlexDirection::Row,
                };
                let mut flex = Flex::new(direction);
                if let Some(spacing) = self.number(element, "spacing") {
                    flex = flex.spacing(spacing);
                }
                if let Some(justify) = self.justify(element, "justify") {
                    flex = flex.justify(justify);
                }
                if let Some(align) = self.align_items(element, "align") {
                    flex = flex.align(align);
                }
                with_children(WidgetNode::new(flex), children)
            }
            "overlay" => {
                let mut overlay = Overlay::new();
                if let Some(justify) = self.justify(element, "justify") {
                    overlay = overlay.justify(justify);
                }
                if let Some(align) = self.align(element, "align") {
                    overlay = overlay.align(align);
                }
                if let Some(inset) = self.number(element, "inset") {
                    overlay = overlay.inset(Edges::all(inset));
                }
                if let Some(scrim) = self.color(element, "scrim") {
                    overlay = overlay.scrim(scrim);
                }
                with_children(WidgetNode::new(overlay), children)
            }
            "popup" => {
                let mut popup = Popup::new(etui::core::geometry::Rect::ZERO);
                if let Some(open) = self.boolean(element, "open") {
                    popup = popup.open(open);
                }
                if self.boolean(element, "above").unwrap_or(false) {
                    popup = popup.above();
                }
                if let Some(offset) = self.number(element, "offset") {
                    popup = popup.offset(offset);
                }
                with_children(WidgetNode::new(popup), children)
            }
            "scroll-view" => {
                let mut view = ScrollView::new();
                if let Some(direction) = self.string(element, "direction") {
                    view = view.direction(match direction.as_str() {
                        "horizontal" => ScrollDirection::Horizontal,
                        "both" => ScrollDirection::Both,
                        _ => ScrollDirection::Vertical,
                    });
                }
                if let Some(scrollbar) = self.boolean(element, "scrollbar") {
                    view = view.scrollbar(scrollbar);
                }
                with_children(WidgetNode::new(view), children)
            }
            "split-pane" => {
                let vertical = self.string(element, "direction").as_deref() == Some("vertical");
                let mut split = if vertical {
                    SplitPane::vertical()
                } else {
                    SplitPane::new()
                };
                if let Some(fraction) = self.number(element, "fraction") {
                    split = split.fraction(fraction);
                }
                if let Some(divider) = self.number(element, "divider") {
                    split = split.divider(divider);
                }
                let min_first = self.number(element, "min-first");
                let min_second = self.number(element, "min-second");
                if min_first.is_some() || min_second.is_some() {
                    split = split.min_sizes(min_first.unwrap_or(0.0), min_second.unwrap_or(0.0));
                }
                if let Some(resizable) = self.boolean(element, "resizable") {
                    split = split.resizable(resizable);
                }
                with_children(WidgetNode::new(split), children)
            }
            "label" => {
                let text = self
                    .string(element, "text")
                    .or_else(|| Some(element.text()))
                    .filter(|text| !text.is_empty())
                    .unwrap_or_default();
                let wrap = self.boolean(element, "wrap").unwrap_or(false);
                let mut label = Label::new(text).with_wrap(wrap);
                if let Some(size) = self.number(element, "size") {
                    label = label.with_font_size(size);
                }
                if let Some(color) = self.color(element, "color") {
                    label = label.with_color(color);
                }
                WidgetNode::new(label)
            }
            "button" => {
                let label = self
                    .string(element, "label")
                    .or_else(|| Some(element.text()).filter(|text| !text.is_empty()))
                    .unwrap_or_default();
                let enabled = self.boolean(element, "enabled").unwrap_or(true);
                let mut button = Button::new(label).enabled(enabled);
                if let Some(cb_attr) = attribute(element, "on-press").or_else(|| attribute(element, "on-click")) {
                    let binding = match &cb_attr.value {
                        Some(AttributeValue::Binding(b)) => Some(b.clone()),
                        Some(AttributeValue::String(s)) => crate::ast::BindingRef::parse(s),
                        _ => None,
                    };
                    if let Some(binding) = binding {
                        if let Some(cb) = self.resolve_callback(&binding.path.join(".")) {
                            button = button.on_click(move || cb());
                        } else {
                            self.error(format!("unresolved callback binding `{}`", binding.as_reference()), cb_attr.span);
                        }
                    } else {
                        self.error("on-press expects a binding reference like @handler", cb_attr.span);
                    }
                }
                WidgetNode::new(button)
            }
            "checkbox" => {
                let label = self.string(element, "label").unwrap_or_default();
                let mut w = Checkbox::new(label);
                if let Some(v) = self.boolean(element, "checked") { w = w.checked(v); }
                if let Some(v) = self.boolean(element, "enabled") { w = w.enabled(v); }
                if let Some(binding) = self.binding_ref_from_attr(element, "bind-checked") {
                    if let Some(shared) = self.resolve_shared_binding(&binding) {
                        if let Some(v) = shared.get().as_bool() { w = w.checked(v); }
                        let shared2 = shared.clone();
                        w = w.on_change(move |v| {
                            let cur = shared2.get().as_bool();
                            if cur != Some(v) { shared2.set(BindingValue::Bool(v)); }
                        });
                    }
                }
                WidgetNode::new(w)
            }
            "combo-box" => {
                let items = self.string(element, "items").unwrap_or_default()
                    .split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
                let mut w = ComboBox::new(items);
                if let Some(i) = self.number(element, "selected") { w = w.selected(i as usize); }
                WidgetNode::new(w)
            }
            "text-area" => {
                let mut w = TextArea::new();
                if let Some(text) = self.string(element, "text") { w = w.text(text); }
                if let Some(ph) = self.string(element, "placeholder") { w = w.placeholder(ph); }
                WidgetNode::new(w)
            }
            "tooltip" => {
                let text = self.string(element, "text").unwrap_or_default();
                let mut node = WidgetNode::new(Tooltip::new(text));
                for child in children { node = node.child(child); }
                node
            }
            "progress-bar" => {
                let mut w = ProgressBar::new();
                if let Some(v) = self.number(element, "value") { w = w.value(v); }
                // min/max not directly exposed as builder in same form; keep basic value
                WidgetNode::new(w)
            }
            "spinner" => {
                let w = Spinner::new();
                let _ = self.number(element, "size"); // no builder yet
                WidgetNode::new(w)
            }
            "form-field" => {
                let label = self.string(element, "label").unwrap_or_default();
                let mut node = WidgetNode::new(FormField::new(label));
                for child in children { node = node.child(child); }
                node
            }
            "menu-bar" => {
                let items = self.string(element, "items").unwrap_or_default()
                    .split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
                let w = MenuBar::new(items);
                WidgetNode::new(w)
            }
            "code-editor" => {
                let mut w = CodeEditor::new();
                if let Some(text) = self.string(element, "text") { w = w.text(text); }
                if let Some(lang) = self.string(element, "language") { w = w.language(lang); }
                WidgetNode::new(w)
            }
            "text-input" => {
                let mut input = TextInput::new();
                if let Some(placeholder) = self.string(element, "placeholder") {
                    input = input.placeholder(placeholder);
                }
                if let Some(value) = self.string(element, "value") {
                    input.set_text(value);
                }
                if let Some(size) = self.number(element, "font-size") {
                    input = input.font_size(size);
                }
                if let Some(binding) = self.binding_ref_from_attr(element, "bind-value") {
                    if let Some(shared) = self.resolve_shared_binding(&binding) {
                        if let Some(v) = shared.get().as_str_owned() { input.set_text(v); }
                        let shared_src = shared.clone();
                        input = input.bind_source(move || shared_src.get().as_str_owned().unwrap_or_default());
                        let shared2 = shared.clone();
                        input = input.on_change(move |v| {
                            let cur = shared2.get().as_str_owned();
                            if cur.as_deref() != Some(v.as_str()) { shared2.set(BindingValue::String(v)); }
                        });
                    }
                }
                WidgetNode::new(input)
            }
            "list" => {
                let mut list = List::new();
                if let Some(spacing) = self.number(element, "spacing") {
                    list = list.spacing(spacing);
                }
                if let Some(selected) = self.number(element, "selected") {
                    list.set_selected(Some(selected as usize));
                }
                with_children(WidgetNode::new(list), children)
            }
            "table" => {
                let columns = self.number(element, "columns").unwrap_or(1.0) as usize;
                let mut table = Table::new(columns.max(1));
                if let Some(spacing) = self.number(element, "spacing") {
                    table = table.spacing(spacing);
                }
                if let Some(rows) = self.number(element, "header-rows") {
                    table = table.header_rows(rows as usize);
                }
                with_children(WidgetNode::new(table), children)
            }
            "tabs" => {
                let titles = self
                    .string(element, "titles")
                    .map(|titles| titles.split(',').map(|title| title.trim().to_owned()).collect::<Vec<_>>())
                    .unwrap_or_default();
                let mut tabs = Tabs::new(titles);
                if let Some(selected) = self.number(element, "selected") {
                    tabs = tabs.selected(selected as usize);
                }
                if let Some(height) = self.number(element, "tab-height") {
                    tabs = tabs.tab_height(height);
                }
                with_children(WidgetNode::new(tabs), children)
            }
            "tree" => with_children(WidgetNode::new(Tree::new()), children),
            "tree-node" => {
                let label = self.required_string(element, "label").unwrap_or_default();
                let mut node = TreeNode::new(label);
                if let Some(expanded) = self.boolean(element, "expanded") {
                    node = node.expanded(expanded);
                }
                if let Some(indent) = self.number(element, "indent") {
                    node = node.indent(indent);
                }
                with_children(WidgetNode::new(node), children)
            }
            "dialog" => {
                let title = self.required_string(element, "title").unwrap_or_default();
                let mut dialog = Dialog::new(title);
                if let Some(open) = self.boolean(element, "open") {
                    dialog = dialog.open(open);
                }
                if let Some(width) = self.number(element, "width") {
                    dialog = dialog.width(width);
                }
                if let Some(height) = self.number(element, "height") {
                    dialog = dialog.height(height);
                }
                with_children(WidgetNode::new(dialog), children)
            }
            "menu" => {
                let mut menu = Menu::new();
                if let Some(spacing) = self.number(element, "spacing") {
                    menu = menu.spacing(spacing);
                }
                with_children(WidgetNode::new(menu), children)
            }
            "menu-item" => {
                let label = self.required_string(element, "label").unwrap_or_default();
                let mut item = MenuItem::new(label);
                if let Some(shortcut) = self.string(element, "shortcut") {
                    item = item.shortcut(shortcut);
                }
                if let Some(enabled) = self.boolean(element, "enabled") {
                    item = item.enabled(enabled);
                }
                WidgetNode::new(item)
            }
            "context-menu" => with_children(WidgetNode::new(ContextMenu::new()), children),
            "toolbar" => {
                let mut toolbar = Toolbar::new();
                if let Some(spacing) = self.number(element, "spacing") {
                    toolbar = toolbar.spacing(spacing);
                }
                if let Some(align) = self.align_items(element, "align") {
                    toolbar = toolbar.align(align);
                }
                with_children(WidgetNode::new(toolbar), children)
            }
            "image" => {
                let raw = self.number(element, "image").unwrap_or(0.0) as u64;
                let mut image = Image::new(ImageId::from_raw(raw));
                if let Some(fit) = self.string(element, "fit") {
                    image = image.with_fit(match fit.as_str() {
                        "fill" => ImageFit::Fill,
                        "cover" => ImageFit::Cover,
                        "none" => ImageFit::None,
                        _ => ImageFit::Contain,
                    });
                }
                if let Some(opacity) = self.number(element, "opacity") {
                    image = image.with_opacity(opacity);
                }
                WidgetNode::new(image)
            }
            "media-placeholder" => {
                let kind = match self.string(element, "kind").as_deref() {
                    Some("audio") => etui::render::placeholder::MediaKind::Audio,
                    Some("video") => etui::render::placeholder::MediaKind::Video,
                    _ => etui::render::placeholder::MediaKind::Image,
                };
                let mut placeholder = MediaPlaceholder::new(kind);
                let width = self.number(element, "width");
                let height = self.number(element, "height");
                if let (Some(width), Some(height)) = (width, height) {
                    placeholder = placeholder.with_size(Size::new(width, height));
                }
                WidgetNode::new(placeholder)
            }
            "slider" => {
                let min = self.number(element, "min").unwrap_or(0.0);
                let max = self.number(element, "max").unwrap_or(100.0);
                let mut value = self.number(element, "value").unwrap_or(min);
                let mut bound = None;
                if let Some(binding) = self.binding_ref_from_attr(element, "bind-value") {
                    if let Some(shared) = self.resolve_shared_binding(&binding) {
                        if let Some(v) = shared.get().as_number() { value = v; }
                        bound = Some(shared);
                    }
                }
                let mut slider = Slider::new(min, max, value);
                if let Some(step) = self.number(element, "step") { slider = slider.step(step); }
                if let Some(enabled) = self.boolean(element, "enabled") { slider = slider.enabled(enabled); }
                if let Some(shared) = bound {
                    slider = slider.on_change(move |v| {
                        let cur = shared.get().as_number();
                        if cur.map(|c| (c - v).abs() > f32::EPSILON).unwrap_or(true) { shared.set(BindingValue::Number(v)); }
                    });
                }
                WidgetNode::new(slider)
            }
            "spin-box" => {
                let min = self.number(element, "min").unwrap_or(0.0);
                let max = self.number(element, "max").unwrap_or(100.0);
                let mut value = self.number(element, "value").unwrap_or(min);
                let mut bound = None;
                if let Some(binding) = self.binding_ref_from_attr(element, "bind-value") {
                    if let Some(shared) = self.resolve_shared_binding(&binding) {
                        if let Some(v) = shared.get().as_number() { value = v; }
                        bound = Some(shared);
                    }
                }
                let mut spin = SpinBox::new(min, max, value);
                if let Some(step) = self.number(element, "step") { spin = spin.step(step); }
                if let Some(enabled) = self.boolean(element, "enabled") { spin = spin.enabled(enabled); }
                if let Some(shared) = bound {
                    spin = spin.on_change(move |v| {
                        let cur = shared.get().as_number();
                        if cur.map(|c| (c - v).abs() > f32::EPSILON).unwrap_or(true) { shared.set(BindingValue::Number(v)); }
                    });
                }
                WidgetNode::new(spin)
            }
            "separator" => {
                let mut sep = match self.string(element, "orientation").as_deref() {
                    Some("vertical") => Separator::vertical(),
                    _ => Separator::horizontal(),
                };
                if let Some(thickness) = self.number(element, "thickness") { sep = sep.thickness(thickness); }
                WidgetNode::new(sep)
            }
            "nav-rail" => {
                let items = self.string(element, "items").unwrap_or_default()
                    .split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
                let mut nav = NavRail::new(items);
                if let Some(selected) = self.number(element, "selected") { nav = nav.selected(selected as usize); }
                WidgetNode::new(nav)
            }
            "virtual-list" | "drop-target" | "open-write-editor" => {
                self.error(
                    format!("`{name}` needs a Rust callback or type and cannot be lowered from markup alone"),
                    element.name_span,
                );
                return None;
            }
            _ => {
                self.error(format!("unsupported element `{name}`"), element.name_span);
                return None;
            }
        };
        Some(widget)
    }

    // -- typed attribute helpers -------------------------------------------

    fn boolean_attr(&mut self, attr: &Attribute, element: &Element, name: &str) -> Option<bool> {
        match &attr.value {
            Some(AttributeValue::Boolean(value)) => Some(*value),
            Some(AttributeValue::Binding(binding)) => {
                match self.resolve_binding(binding) {
                    Some(BindingValue::Bool(v)) => Some(v),
                    Some(other) => { self.error(format!("binding `{}` expected bool, got {:?}", binding.as_reference(), other), attr.span); None }
                    None if self.bindings.is_none() => { self.error(format!("binding `{}` needs a binding-aware lowering context", binding.as_reference()), attr.span); None }
                    None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attr.span); None }
                }
            }
            Some(AttributeValue::String(text)) => {
                if self.bindings.is_some() {
                    if let Some(binding) = crate::ast::BindingRef::parse(text) {
                        return match self.resolve_binding(&binding) {
                            Some(BindingValue::Bool(v)) => Some(v),
                            Some(other) => { self.error(format!("binding `{}` expected bool, got {:?}", binding.as_reference(), other), attr.span); None }
                            None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attr.span); None }
                        };
                    }
                }
                match text.as_str() {
                    "true" => Some(true), "false" => Some(false),
                    _ => { self.error(format!("attribute `{name}` on `{}` expects a boolean, got \"{text}\"", element.name), attr.span); None }
                }
            }
            None => Some(true),
            Some(other) => { self.error(format!("attribute `{name}` on `{}` expects a boolean, got {other:?}", element.name), attr.span); None }
        }
    }

    fn string(&mut self, element: &Element, name: &str) -> Option<String> {
        let attribute = attribute(element, name)?;
        match &attribute.value {
            Some(AttributeValue::String(text)) => {
                if self.bindings.is_some() {
                    if let Some(binding) = crate::ast::BindingRef::parse(text) {
                        return match self.resolve_binding(&binding) {
                            Some(BindingValue::String(s)) => Some(s),
                            Some(BindingValue::Number(n)) => Some(n.to_string()),
                            Some(BindingValue::Bool(b)) => Some(b.to_string()),
                            Some(other) => { self.error(format!("binding `{}` cannot be used as string: {:?}", binding.as_reference(), other), attribute.span); None }
                            None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attribute.span); None }
                        };
                    }
                }
                Some(text.clone())
            }
            Some(AttributeValue::Binding(binding)) => {
                match self.resolve_binding(binding) {
                    Some(BindingValue::String(s)) => Some(s),
                    Some(BindingValue::Number(n)) => Some(n.to_string()),
                    Some(BindingValue::Bool(b)) => Some(b.to_string()),
                    Some(other) => { self.error(format!("binding `{}` cannot be used as string: {:?}", binding.as_reference(), other), attribute.span); None }
                    None if self.bindings.is_none() => { self.error(format!("binding `{}` needs a binding-aware lowering context", binding.as_reference()), attribute.span); None }
                    None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attribute.span); None }
                }
            }
            Some(other) => {
                self.error(
                    format!(
                        "attribute `{name}` on `{}` expects a string, got {other:?}",
                        element.name
                    ),
                    attribute.span,
                );
                None
            }
            None => {
                self.error(
                    format!("attribute `{name}` on `{}` needs a value", element.name),
                    attribute.span,
                );
                None
            }
        }
    }

    fn required_string(&mut self, element: &Element, name: &str) -> Option<String> {
        let value = self.string(element, name);
        if value.is_none() && attribute(element, name).is_none() {
            self.error(
                format!("missing required attribute `{name}` on `{}`", element.name),
                element.name_span,
            );
        }
        value
    }

    fn number(&mut self, element: &Element, name: &str) -> Option<f32> {
        let attribute = attribute(element, name)?;
        match &attribute.value {
            Some(AttributeValue::Number(number)) => Some(*number),
            Some(AttributeValue::Binding(binding)) => {
                match self.resolve_binding(binding) {
                    Some(BindingValue::Number(n)) => Some(n),
                    Some(other) => { self.error(format!("binding `{}` expected number, got {:?}", binding.as_reference(), other), attribute.span); None }
                    None if self.bindings.is_none() => { self.error(format!("binding `{}` needs a binding-aware lowering context", binding.as_reference()), attribute.span); None }
                    None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attribute.span); None }
                }
            }
            // Quoted values are strings in the markup model, but a widget
            // property expecting a number accepts `spacing="8"`.
            Some(AttributeValue::String(text)) => {
                if self.bindings.is_some() {
                    if let Some(binding) = crate::ast::BindingRef::parse(text) {
                        return match self.resolve_binding(&binding) {
                            Some(BindingValue::Number(n)) => Some(n),
                            Some(other) => { self.error(format!("binding `{}` expected number, got {:?}", binding.as_reference(), other), attribute.span); None }
                            None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attribute.span); None }
                        };
                    }
                }
                match text.parse::<f32>() {
                    Ok(number) if number.is_finite() => Some(number),
                    _ => {
                        self.error(
                            format!(
                                "attribute `{name}` on `{}` expects a number, got \"{text}\"",
                                element.name
                            ),
                            attribute.span,
                        );
                        None
                    }
                }
            }
            Some(other) => {
                self.error(
                    format!(
                        "attribute `{name}` on `{}` expects a number, got {other:?}",
                        element.name
                    ),
                    attribute.span,
                );
                None
            }
            None => {
                self.error(
                    format!("attribute `{name}` on `{}` needs a value", element.name),
                    attribute.span,
                );
                None
            }
        }
    }

    fn boolean(&mut self, element: &Element, name: &str) -> Option<bool> {
        let attribute = attribute(element, name)?;
        match &attribute.value {
            Some(AttributeValue::Boolean(value)) => Some(*value),
            Some(AttributeValue::Binding(binding)) => {
                match self.resolve_binding(binding) {
                    Some(BindingValue::Bool(v)) => Some(v),
                    Some(other) => { self.error(format!("binding `{}` expected bool, got {:?}", binding.as_reference(), other), attribute.span); None }
                    None if self.bindings.is_none() => { self.error(format!("binding `{}` needs a binding-aware lowering context", binding.as_reference()), attribute.span); None }
                    None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attribute.span); None }
                }
            }
            Some(AttributeValue::String(text)) => {
                if self.bindings.is_some() {
                    if let Some(binding) = crate::ast::BindingRef::parse(text) {
                        return match self.resolve_binding(&binding) {
                            Some(BindingValue::Bool(v)) => Some(v),
                            Some(other) => { self.error(format!("binding `{}` expected bool, got {:?}", binding.as_reference(), other), attribute.span); None }
                            None => { self.error(format!("unresolved binding `{}`", binding.as_reference()), attribute.span); None }
                        };
                    }
                }
                match text.as_str() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => {
                        self.error(
                            format!(
                                "attribute `{name}` on `{}` expects a boolean, got \"{text}\"",
                                element.name
                            ),
                            attribute.span,
                        );
                        None
                    }
                }
            }
            Some(other) => {
                self.error(
                    format!(
                        "attribute `{name}` on `{}` expects a boolean, got {other:?}",
                        element.name
                    ),
                    attribute.span,
                );
                None
            }
            None => Some(true),
        }
    }

    fn color(&mut self, element: &Element, name: &str) -> Option<Color> {
        let text = self.string(element, name)?;
        match parse_color(&text) {
            Some(color) => Some(color),
            None => {
                self.error(
                    format!("invalid color `{text}` for `{name}` on `{}`", element.name),
                    attribute(element, name).map_or(element.span, |attribute| attribute.span),
                );
                None
            }
        }
    }

    fn align(&mut self, element: &Element, name: &str) -> Option<Align> {
        let value = self.string(element, name)?;
        Some(match value.as_str() {
            "start" => Align::Start,
            "center" => Align::Center,
            "end" => Align::End,
            "stretch" => Align::Stretch,
            other => {
                self.error(format!("unknown alignment `{other}`"), element.span);
                return None;
            }
        })
    }

    fn justify(&mut self, element: &Element, name: &str) -> Option<Justify> {
        let value = self.string(element, name)?;
        Some(match value.as_str() {
            "start" => Justify::Start,
            "end" => Justify::End,
            "center" => Justify::Center,
            "space-between" => Justify::SpaceBetween,
            "space-around" => Justify::SpaceAround,
            "space-evenly" => Justify::SpaceEvenly,
            other => {
                self.error(format!("unknown justification `{other}`"), element.span);
                return None;
            }
        })
    }

    fn align_items(&mut self, element: &Element, name: &str) -> Option<AlignItems> {
        let value = self.string(element, name)?;
        Some(match value.as_str() {
            "start" => AlignItems::Start,
            "center" => AlignItems::Center,
            "end" => AlignItems::End,
            "stretch" => AlignItems::Stretch,
            "baseline" => AlignItems::Baseline,
            other => {
                self.error(format!("unknown alignment `{other}`"), element.span);
                return None;
            }
        })
    }
}

fn with_children(node: WidgetNode, children: Vec<WidgetNode>) -> WidgetNode {
    children.into_iter().fold(node, WidgetNode::child)
}

fn kind_name(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::String => "a string",
        ValueKind::Number => "a number",
        ValueKind::Boolean => "a boolean",
        ValueKind::Any => "any value",
    }
}

/// Whether a value is acceptable for a kind, allowing quoted numbers and
/// booleans that widgets coerce.
fn accepts(kind: ValueKind, value: &AttributeValue) -> bool {
    if kind.accepts(value) {
        return true;
    }
    match (kind, value) {
        (ValueKind::Number, AttributeValue::String(text)) => {
            text.parse::<f32>().is_ok_and(f32::is_finite)
        }
        (ValueKind::Boolean, AttributeValue::String(text)) => {
            matches!(text.as_str(), "true" | "false")
        }
        _ => false,
    }
}

/// Finds an attribute by normalized kebab-case name.
fn attribute<'e>(element: &'e Element, name: &str) -> Option<&'e Attribute> {
    element
        .attributes
        .iter()
        .find(|attribute| kebab_case(&attribute.name) == name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn split_panes_accept_a_direction() {
        lower_ok(r#"<split-pane direction="vertical" />"#);
    }

    #[test]
    fn disabled_buttons_stay_disabled() {
        let lowered = lower_ok(r#"<button label="Send" enabled="false" />"#);
        assert!(!lowered.roots[0].widget().focusable());
    }

    #[test]
    fn labels_follow_the_theme_unless_overridden() {
        use etui::widgets::{MeasureCtx, Theme};

        let mut theme = Theme::light();
        theme.font_size = 30.0;
        theme.line_height = 40.0;
        let mut text = etui::render::text::SimpleTextSystem::default();
        let mut height = |source: &str| {
            let mut lowered = lower_ok(source);
            let mut ctx = MeasureCtx {
                text: &mut text,
                theme: &theme,
            };
            let limits = etui::core::geometry::Constraints::loose(
                etui::core::geometry::Size::new(500.0, 500.0),
            );
            lowered.roots[0].measure(&mut ctx, limits).height
        };
        assert!(height("<label text='a' />") > height("<label text='a' size='10' />"));
    }

    use super::*;
    use crate::parse;

    fn lower_source(source: &str) -> LowerResult {
        let parsed = parse(source);
        assert!(parsed.is_ok(), "parse errors: {:?}", parsed.errors);
        lower(&parsed.document, &Registry::builtin())
    }

    fn lower_ok(source: &str) -> LowerResult {
        let lowered = lower_source(source);
        assert!(lowered.is_ok(), "lower errors: {:?}", lowered.errors);
        lowered
    }

    #[test]
    fn lowers_elements_and_children() {
        let lowered = lower_ok(
            r#"<column spacing="8">
                 <label text="Hi" />
                 <button label="Go" />
               </column>"#,
        );
        assert_eq!(lowered.roots.len(), 1);
        assert_eq!(lowered.roots[0].children().len(), 2);
    }

    #[test]
    fn normalizes_kebab_case_names() {
        let lowered = lower_ok(r#"<TextInput placeholder="x" /><text_input placeholder="y" />"#);
        assert_eq!(lowered.roots.len(), 2);
    }

    #[test]
    fn plain_lowering_reports_bindings_without_a_resolution_context() {
        let lowered = lower_source(r#"<label text=@status />"#);
        assert!(!lowered.is_ok());
        assert!(lowered.errors[0].message.contains("binding `@status` needs a binding-aware lowering context"));
    }

    #[test]
    fn lowers_typed_attributes() {
        let lowered = lower_ok(r#"<split-pane fraction=0.3 divider=6 resizable=false />"#);
        assert!(lowered.is_ok());
        let lowered = lower_ok(r#"<sized-box width=120 height=40 />"#);
        assert!(lowered.is_ok());
    }

    #[test]
    fn reports_unknown_elements() {
        let lowered = lower_source("<mail-client />");
        assert!(!lowered.is_ok());
        assert!(lowered.errors[0].message.contains("unknown element"));
        assert!(lowered.roots.is_empty());
    }

    #[test]
    fn reports_unknown_attributes() {
        let lowered = lower_source(r#"<label text="Hi" paddingg=4 />"#);
        assert!(!lowered.is_ok());
        assert!(
            lowered.errors.iter().any(|error| error.message.contains("unknown attribute")),
            "{:?}",
            lowered.errors
        );
        assert_eq!(lowered.roots.len(), 1, "the element is still lowered");
    }

    #[test]
    fn reports_wrong_value_kinds() {
        let lowered = lower_source(r#"<column spacing="wide" />"#);
        assert!(!lowered.is_ok());
        assert!(lowered.errors[0].message.contains("expects a number"));
    }

    #[test]
    fn reports_missing_required_attributes() {
        let lowered = lower_source("<menu-item />");
        assert!(!lowered.is_ok());
        assert!(
            lowered.errors.iter().any(|error| error.message.contains("missing required attribute `label`")),
            "{:?}",
            lowered.errors
        );
    }

    #[test]
    fn reports_child_policy_violations() {
        let lowered = lower_source("<text-input><label text=\"x\" /></text-input>");
        assert!(!lowered.is_ok());
        assert!(lowered.errors[0].message.contains("does not accept child elements"));
    }

    #[test]
    fn text_content_becomes_a_label() {
        let mut lowered = lower_ok("<label>Hello</label>");
        assert_eq!(lowered.roots.len(), 1);
        // The label paints its text.
        let theme = etui::widgets::Theme::light();
        let mut text = etui::render::text::SimpleTextSystem::default();
        let mut scene = etui::render::scene::Scene::new();
        let mut ctx = etui::widgets::PaintCtx {
            painter: &mut scene,
            text: &mut text,
            theme: &theme,
            rect: etui::core::geometry::Rect::new(0.0, 0.0, 100.0, 20.0),
            scale_factor: 1.0,
        };
        lowered.roots[0].widget_mut().paint(&mut ctx, &[]);
        assert!(matches!(
            scene.commands()[0],
            etui::render::scene::PaintCommand::DrawText { .. }
        ));
    }

    #[test]
    fn reports_top_level_text_and_keeps_comments_out() {
        let parsed = parse("hello<!-- note --><label text=\"x\" />");
        let lowered = lower(&parsed.document, &Registry::builtin());
        assert_eq!(lowered.roots.len(), 1);
        assert_eq!(lowered.errors.len(), 1, "top-level text is an error");
    }

    #[test]
    fn parses_colors() {
        assert_eq!(parse_color("#ff0000"), Some(Color::rgb(255, 0, 0)));
        assert_eq!(parse_color("#0f08"), Some(Color::rgba(0, 255, 0, 136)));
        assert_eq!(parse_color("#abc"), Some(Color::rgb(170, 187, 204)));
        assert_eq!(parse_color("white"), Some(Color::WHITE));
        assert_eq!(parse_color("transparent"), Some(Color::TRANSPARENT));
        assert_eq!(parse_color("notacolor"), None);
        assert_eq!(parse_color("#12345"), None);
    }

    #[test]
    fn callback_elements_report_a_clear_error() {
        let lowered = lower_source("<virtual-list stride=20 count=10 />");
        assert!(!lowered.is_ok());
        assert!(lowered.errors[0].message.contains("Rust callback"));
    }
}

