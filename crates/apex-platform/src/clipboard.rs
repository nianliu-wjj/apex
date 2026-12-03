use std::path::PathBuf;

use crate::ClipboardError;

/// Clipboard commands shared by native windows and test or embedded hosts.
pub trait Clipboard {
    /// Reads Unicode plain text.
    /// # Errors
    /// Returns an error when text is unavailable or the clipboard cannot be accessed.
    fn read_text(&mut self) -> Result<String, ClipboardError>;

    /// Writes Unicode plain text.
    /// # Errors
    /// Returns an error when the clipboard cannot be written.
    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError>;

    /// Writes HTML markup with an optional plain-text representation.
    /// # Errors
    /// Returns an error when the clipboard cannot be written.
    fn write_html(&mut self, html: &str, alternative: Option<&str>) -> Result<(), ClipboardError>;

    /// Reads file paths from a native file clipboard without opening the files.
    /// # Errors
    /// Returns an error when file paths are unavailable or the clipboard cannot be accessed.
    fn read_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError>;
}

/// Connection to the system clipboard. Keep it alive while the application owns copied
/// content: X11 and some Wayland environments transfer the data on demand.
pub struct SystemClipboard(arboard::Clipboard);

impl SystemClipboard {
    /// Opens a connection to the desktop's clipboard.
    /// # Errors
    /// Returns an error when the native clipboard is not accessible.
    pub fn new() -> Result<Self, ClipboardError> {
        arboard::Clipboard::new().map(Self)
    }
}

impl Clipboard for SystemClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        self.0.get_text()
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.0.set_text(text)
    }

    fn write_html(&mut self, html: &str, alternative: Option<&str>) -> Result<(), ClipboardError> {
        self.0.set().html(html, alternative)
    }

    fn read_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        self.0.get().file_list()
    }
}
