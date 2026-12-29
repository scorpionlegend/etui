//! Widgets, layout, focus and event routing for ETUI.
//!
//! Custom widgets are first-class: applications implement [`widget::Widget`]
//! and plug them into the same [`node::WidgetNode`] tree as built-in controls.
//! Rich editors can additionally expose a
//! [`etui_core::text_input::TextInputClient`] to receive native IME and
//! keyboard input.

#![forbid(unsafe_code)]

pub mod accelerator;
pub mod animation;
pub mod button;
pub mod checkbox;
pub mod code_editor;
pub mod combo_box;
pub mod composition;
pub mod containers;
pub mod context;
pub mod data_table;
pub mod dialog_flow;
pub mod dialog;
pub mod drop;
pub mod form_field;
pub mod group_box;
pub mod grid;
pub mod label;
pub mod link;
pub mod list;
pub mod media;
pub mod menu;
pub mod model;
pub mod model_list;
pub mod model_tree;
pub mod node;
pub mod overlay;
pub mod progress;
pub mod radio_button;
pub mod scroll;
pub mod split;
pub mod slider;
pub mod spinbox;
pub mod separator;
pub mod nav_rail;
pub mod state;
pub mod style;
pub mod switch;
pub mod tabs;
pub mod text_area;
pub mod text_input;
pub mod title_bar;
pub mod toolbar;
pub mod tooltip;
pub mod tree_view;
pub mod theme;
pub mod tree;
pub mod widget;

pub use accelerator::Accelerator;
pub use animation::{Clock, Easing, Keyframe, ManualClock, RealClock, Timeline, Transition};
pub use state::{StateDef, StateMachine, TransitionSpec};
pub use button::Button;
pub use checkbox::Checkbox;
pub use code_editor::{CodeEditor, Diagnostic, SyntaxKind};
pub use combo_box::ComboBox;
pub use dialog::Dialog;
pub use dialog_flow::{AlertDialog, ConfirmDialog, FilePickerField};
pub use data_table::{CellValue, ColumnKind, DataTable, SortState, TableColumn, TableModel, VecTableModel};
pub use drop::DropTarget;
pub use form_field::FormField;
pub use group_box::GroupBox;
pub use grid::{Grid, GridCell, GridColumns};
pub use list::{List, Table};
pub use composition::{field_row, form_section, nav_shell};
pub use containers::{
    Align, AlignItems, Border, Column, Flex, FlexDirection, Justify, Panel, Row, SizedBox, Stack,
};
pub use context::{EventCtx, EventServices, LayoutCtx, MeasureCtx, PaintCtx};
pub use etui_core::cursor::CursorIcon;
pub use label::Label;
pub use link::Link;
pub use media::{Image, MediaPlaceholder};
pub use model::{ListItem, ListModel, ModelCommand, TreeModel, VecListModel};
pub use model_list::ModelList;
pub use model_tree::ModelTreeView;
pub use menu::{ContextMenu, Menu, MenuBar, MenuItem};
pub use nav_rail::NavRail;
pub use separator::{Orientation, Separator};
pub use radio_button::RadioButton;
pub use node::WidgetNode;
pub use overlay::{Overlay, Popup};
pub use progress::{ProgressBar, Spinner};
pub use scroll::{ScrollDirection, ScrollView, VirtualList};
pub use slider::Slider;
pub use spinbox::SpinBox;
pub use split::{SplitDirection, SplitPane};
pub use style::{
    Declaration, Property, ResolvedStyle, State, StateSet, StyleRule, StyleSheet, StyleTheme,
    Token, TokenSet, TokenValue,
};
pub use switch::Switch;
pub use tabs::Tabs;
pub use text_area::TextArea;
pub use title_bar::TitleBar;
pub use toolbar::Toolbar;
pub use tooltip::Tooltip;
pub use tree_view::{Tree, TreeNode};
pub use text_input::TextInput;
/// Slint-style alias for single-line text input.
pub type LineEdit = TextInput;
pub use theme::Theme;
pub use tree::{DispatchOutcome, WidgetTree};
pub use widget::Widget;
