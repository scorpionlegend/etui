//! Simple model traits for data-driven controls.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem { pub label: String, pub enabled: bool }
impl ListItem { #[must_use] pub fn new(label: impl Into<String>) -> Self { Self { label: label.into(), enabled: true } } }
impl From<&str> for ListItem { fn from(v:&str)->Self{Self::new(v)} }
impl From<String> for ListItem { fn from(v:String)->Self{Self::new(v)} }

pub trait ListModel {
    fn len(&self) -> usize;
    fn item(&self, index: usize) -> Option<ListItem>;
    fn is_empty(&self) -> bool { self.len() == 0 }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VecListModel { pub items: Vec<ListItem> }
impl VecListModel { #[must_use] pub fn new(items: Vec<ListItem>) -> Self { Self { items } } }
impl ListModel for VecListModel {
    fn len(&self) -> usize { self.items.len() }
    fn item(&self, index: usize) -> Option<ListItem> { self.items.get(index).cloned() }
}

pub trait TreeModel {
    fn roots(&self) -> Vec<usize>;
    fn children(&self, id: usize) -> Vec<usize>;
    fn label(&self, id: usize) -> String;
}

/// Commands emitted by model-driven controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelCommand {
    Activate(usize),
    Select(usize),
    Edit { row: usize, column: usize, value: String },
    Delete(usize),
}
