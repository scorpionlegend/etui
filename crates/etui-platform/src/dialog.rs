//! Native file dialogs.

use std::path::PathBuf;

/// A file type filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

impl FileFilter {
    #[must_use]
    pub fn new(name: impl Into<String>, extensions: Vec<String>) -> Self {
        Self { name: name.into(), extensions }
    }
}

/// Options for open/save dialogs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDialogOptions {
    pub title: Option<String>,
    pub filters: Vec<FileFilter>,
    pub starting_directory: Option<PathBuf>,
    pub file_name: Option<String>,
}
