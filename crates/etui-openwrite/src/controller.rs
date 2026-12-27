//! Small controller helpers for app/editor integration.

use crate::{OpenWriteEditor, document_from_text};

/// App-owned controller around an [`OpenWriteEditor`] widget.
pub struct EditorController {
    editor: OpenWriteEditor,
    dirty: bool,
}

impl EditorController {
    /// Creates a controller from plain text.
    pub fn from_text(text: &str) -> openwrite::Result<Self> {
        Ok(Self { editor: OpenWriteEditor::from_text(text)?, dirty: false })
    }

    /// Creates a controller from an existing document.
    #[must_use]
    pub fn new(document: openwrite::Document) -> Self {
        Self { editor: OpenWriteEditor::new(document), dirty: false }
    }

    /// The editor widget.
    #[must_use]
    pub fn editor(&self) -> &OpenWriteEditor { &self.editor }
    /// The editor widget mutably.
    pub fn editor_mut(&mut self) -> &mut OpenWriteEditor { &mut self.editor }

    /// Replaces content with plain text.
    pub fn load_text(&mut self, text: &str) -> openwrite::Result<()> {
        let doc = document_from_text(text)?;
        self.editor = OpenWriteEditor::new(doc);
        self.dirty = false;
        Ok(())
    }

    /// Returns plain text for saving.
    #[must_use]
    pub fn save_text(&self) -> String { self.editor.text() }

    /// Marks the document dirty (call after app-observed edits).
    pub fn mark_dirty(&mut self) { self.dirty = true; }
    /// Marks the document clean (after save).
    pub fn mark_clean(&mut self) { self.dirty = false; }
    /// Whether there are unsaved edits.
    #[must_use]
    pub fn is_dirty(&self) -> bool { self.dirty }
}
