//! Helpers for common dialog flows.

use crate::button::Button;
use crate::containers::{Column, Row};
use crate::dialog::Dialog;
use crate::label::Label;
use crate::node::WidgetNode;
use crate::text_input::TextInput;

/// Builds a simple alert dialog body.
#[must_use]
pub fn alert_dialog(title: impl Into<String>, message: impl Into<String>, open: bool) -> WidgetNode {
    let mut dialog = Dialog::new(title).open(open);
    WidgetNode::new(dialog)
        .child(WidgetNode::new(Column::new(12.0))
            .child(WidgetNode::new(Label::new(message.into()).with_wrap(true)))
            .child(WidgetNode::new(Button::new("OK"))))
}

/// Builds a simple confirm dialog body with caller-provided buttons.
#[must_use]
pub fn confirm_dialog(title: impl Into<String>, message: impl Into<String>, open: bool, confirm_label: impl Into<String>, cancel_label: impl Into<String>) -> WidgetNode {
    let dialog = Dialog::new(title).open(open);
    WidgetNode::new(dialog)
        .child(WidgetNode::new(Column::new(12.0))
            .child(WidgetNode::new(Label::new(message.into()).with_wrap(true)))
            .child(WidgetNode::new(Row::new(8.0))
                .child(WidgetNode::new(Button::new(cancel_label.into())))
                .child(WidgetNode::new(Button::new(confirm_label.into())))))
}

/// Builds a file-picker composition row (path field + browse button).
/// The browse button callback should be wired by the app to call platform file dialogs.
#[must_use]
pub fn file_picker_row(path: impl Into<String>, browse_label: impl Into<String>, on_browse: impl FnMut() + 'static) -> WidgetNode {
    WidgetNode::new(Row::new(8.0))
        .child(WidgetNode::new(TextInput::with_text(path)))
        .child(WidgetNode::new(Button::new(browse_label.into()).on_click(on_browse)))
}
