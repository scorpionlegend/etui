//! Small composition helpers for common app layouts.

use crate::containers::{Column, Row};
use crate::label::Label;
use crate::nav_rail::NavRail;
use crate::node::WidgetNode;
use crate::separator::Separator;
use crate::theme::Theme;

/// A titled form section with body content.
#[must_use]
pub fn form_section(title: impl Into<String>, body: Vec<WidgetNode>) -> WidgetNode {
    let mut col = WidgetNode::new(Column::new(8.0))
        .child(WidgetNode::new(Label::new(title.into())))
        .child(WidgetNode::new(Separator::horizontal()));
    for child in body { col = col.child(child); }
    col
}

/// A labeled field row (label + field).
#[must_use]
pub fn field_row(label: impl Into<String>, field: WidgetNode) -> WidgetNode {
    WidgetNode::new(Row::new(8.0))
        .child(WidgetNode::new(Label::new(label.into())))
        .child(field)
}

/// Simple nav shell: left nav rail + content.
#[must_use]
pub fn nav_shell(items: Vec<String>, selected: usize, on_select: impl FnMut(usize) + 'static, content: WidgetNode) -> WidgetNode {
    WidgetNode::new(Row::new(0.0))
        .child(WidgetNode::new(NavRail::new(items).selected(selected).on_select(on_select)))
        .child(WidgetNode::new(Separator::vertical()))
        .child(content)
}
