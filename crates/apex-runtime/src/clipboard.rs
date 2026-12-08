use crate::{Clipboard, ClipboardError, TextCommand, Ui};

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
