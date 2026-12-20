use std::path::PathBuf;

use apex::platform::ClipboardImage;

use crate::runtime::{Clipboard, ClipboardError, TextCommand, Ui};

/// 运行时多格式剪贴板内容快照（文本 / HTML / RGBA 图像 / 文件列表，GPUI 剪贴板对标）。
#[derive(Debug)]
pub enum ClipboardContent {
    /// 纯文本内容。
    Text(String),
    /// HTML 富文本片段。
    Html(String),
    /// RGBA8 图像像素数据。
    Image(ClipboardImage<'static>),
    /// 原生文件列表路径。
    Files(Vec<PathBuf>),
}

/// 按优先级读取系统剪贴板中的富内容（依次尝试图像 → HTML → 文件列表 → 纯文本）。
///
/// # Errors
/// 当剪贴板无任何可读格式或访问失败时返回 [`ClipboardError`]。
pub fn read_rich_clipboard(
    clipboard: &mut impl Clipboard,
) -> Result<ClipboardContent, ClipboardError> {
    if let Ok(img) = clipboard.read_image() {
        return Ok(ClipboardContent::Image(img));
    }
    if let Ok(html) = clipboard.read_html()
        && !html.is_empty()
    {
        return Ok(ClipboardContent::Html(html));
    }
    if let Ok(files) = clipboard.read_files()
        && !files.is_empty()
    {
        return Ok(ClipboardContent::Files(files));
    }
    clipboard.read_text().map(ClipboardContent::Text)
}

#[derive(Clone, Copy)]
pub(crate) enum ClipboardEdit {
    Copy,
    Cut,
    Paste,
}

impl ClipboardEdit {
    pub(crate) fn from_key(character: &str) -> Option<Self> {
        if character.eq_ignore_ascii_case("c") {
            Some(Self::Copy)
        } else if character.eq_ignore_ascii_case("x") {
            Some(Self::Cut)
        } else if character.eq_ignore_ascii_case("v") {
            Some(Self::Paste)
        } else {
            None
        }
    }

    pub(crate) fn can_apply(self, ui: &Ui) -> bool {
        match self {
            Self::Paste => ui.accepts_text() && !ui.is_composing(),
            Self::Copy => ui.has_copy_selection(),
            Self::Cut => ui.accepts_text() && ui.has_copy_selection(),
        }
    }

    pub(crate) fn apply(
        self,
        ui: &mut Ui,
        clipboard: &mut impl Clipboard,
    ) -> Result<bool, ClipboardError> {
        if !self.can_apply(ui) {
            return Ok(false);
        }
        match self {
            Self::Paste => Ok(ui.edit_text(TextCommand::Insert(&clipboard.read_text()?))),
            Self::Copy | Self::Cut => {
                if let Some(text) = ui.clipboard_selection() {
                    clipboard.write_text(&text)?;
                    return Ok(matches!(self, Self::Cut) && ui.edit_text(TextCommand::Delete));
                }
                Ok(false)
            }
        }
    }
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
