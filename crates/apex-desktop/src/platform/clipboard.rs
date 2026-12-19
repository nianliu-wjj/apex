use std::path::PathBuf;

use crate::platform::{ClipboardError, ClipboardImage};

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

    /// Reads HTML markup from the clipboard if supported (rich-doc paste, `REQ-PRO-004`).
    /// # Errors
    /// Returns an error when HTML content is unavailable or unsupported.
    fn read_html(&mut self) -> Result<String, ClipboardError> {
        Err(ClipboardError::ClipboardNotSupported)
    }

    /// Reads file paths from a native file clipboard without opening the files.
    /// # Errors
    /// Returns an error when file paths are unavailable or the clipboard cannot be accessed.
    fn read_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError>;

    /// Reads owned, row-major RGBA pixels from the native image clipboard.
    /// # Errors
    /// Returns an error when images are unavailable, unsupported or cannot be decoded.
    fn read_image(&mut self) -> Result<ClipboardImage<'static>, ClipboardError> {
        Err(ClipboardError::ClipboardNotSupported)
    }

    /// Writes row-major RGBA pixels, with four bytes per pixel.
    /// # Errors
    /// Returns an error for invalid dimensions or pixel length, unsupported images,
    /// or a clipboard that cannot be written.
    fn write_image(&mut self, _image: ClipboardImage<'_>) -> Result<(), ClipboardError> {
        Err(ClipboardError::ClipboardNotSupported)
    }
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

    fn read_image(&mut self) -> Result<ClipboardImage<'static>, ClipboardError> {
        self.0.get_image()
    }

    fn write_image(&mut self, image: ClipboardImage<'_>) -> Result<(), ClipboardError> {
        // The native backend may clear the clipboard before converting the image.
        validate_image(&image)?;
        self.0.set_image(image)
    }
}

fn validate_image(image: &ClipboardImage<'_>) -> Result<(), ClipboardError> {
    let size = image
        .width
        .checked_mul(image.height)
        .and_then(|pixels| pixels.checked_mul(4));
    if image.width == 0 || image.height == 0 || size != Some(image.bytes.len()) {
        return Err(ClipboardError::ConversionFailure);
    }
    Ok(())
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
