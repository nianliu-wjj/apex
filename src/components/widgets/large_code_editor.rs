//! Editable UTF-8 pages over a read-only disk source.

use std::io::{self, ErrorKind, Write};
use std::path::Path;

use apex::editor::LargeTextEdit;

use super::CodeEditor;

const PAGE_BYTES: usize = 64 * 1024;

/// A code editor that loads one bounded byte page at a time, without a full-file line index.
/// Switching pages keeps edits in the piece table. The source file must remain unchanged while
/// open; it is never written by the editor. Line numbers, selection and undo are page-local.
/// Use [`Self::write_to`] to export edits to a separate destination.
pub struct LargeCodeEditor {
    file: LargeTextEdit,
    page: CodeEditor,
    start: u64,
    saved_bytes: u64,
    saved_revision: u64,
}

impl LargeCodeEditor {
    /// Opens a UTF-8 file and reads at most 64 KiB before the first page is available.
    /// The first page enables Rust lexical color if it ends at a line boundary or EOF.
    ///
    /// # Errors
    /// Fails for I/O errors, invalid UTF-8 in the read window, or line endings the
    /// page editor cannot round-trip (mixed LF/CRLF or bare CR in the editable page).
    pub fn open_rust(path: &Path) -> io::Result<Self> {
        let mut file = LargeTextEdit::open(path)?;
        let (page, saved_bytes) = load_page(&mut file, 0)?;
        Ok(Self {
            file,
            page,
            start: 0,
            saved_bytes,
            saved_revision: 0,
        })
    }

    /// The current editable page. Mount a new view of it after advancing successfully;
    /// input sent to a previously mounted page will no longer affect the disk buffer.
    #[must_use]
    pub const fn page(&self) -> &CodeEditor {
        &self.page
    }

    /// Byte offset of the current page in the edited document.
    #[must_use]
    pub const fn page_start(&self) -> u64 {
        self.start
    }

    /// Commits the current page to the piece table and opens the next page, if any.
    /// Returns `false` at EOF, leaving the existing page and its undo history mounted.
    ///
    /// # Errors
    /// A pending IME composition must be committed or cancelled first. If loading the
    /// next page fails, the current page stays mounted and applied edits remain exportable.
    pub fn advance(&mut self) -> io::Result<bool> {
        self.apply_page()?;
        let next = self.start + self.saved_bytes;
        if next == self.file.len_bytes() {
            return Ok(false);
        }
        self.mount_page(next)
    }

    /// Opens the page containing the requested byte after committing current edits. Prefers
    /// a line start found within 32 KiB before that byte. On a longer line, opens a fragment
    /// at a scalar boundary (without splitting CRLF). Neither operation scans the whole file.
    /// Pass `0` to return to the first page, including for an empty document. Returns `false`
    /// if the current page already starts at the computed position and contains the byte.
    ///
    /// # Errors
    /// Rejects nonempty preedit, out-of-range requests, malformed page text and I/O failures
    /// without switching the current page. Earlier edits remain in memory.
    pub fn seek_page_at(&mut self, byte: u64) -> io::Result<bool> {
        self.apply_page()?;
        self.seek_committed_page(byte, false)
    }

    /// Opens a bounded final page that reaches EOF. Saves the active page in memory first.
    ///
    /// # Errors
    /// The same as [`Self::seek_page_at`], except that the destination is always in range.
    pub fn seek_last_page(&mut self) -> io::Result<bool> {
        self.apply_page()?;
        let byte = self
            .file
            .len_bytes()
            .saturating_sub((PAGE_BYTES / 2) as u64);
        self.seek_committed_page(byte, true)
    }

    fn seek_committed_page(&mut self, byte: u64, reach_eof: bool) -> io::Result<bool> {
        let len = self.file.len_bytes();
        if byte >= len && byte != 0 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "byte outside document",
            ));
        }
        let start = if byte == 0 {
            0
        } else {
            page_start_near(&mut self.file, byte)?
        };
        let end = self.start + self.saved_bytes;
        if start == self.start && (len == 0 || byte < end && (!reach_eof || end == len)) {
            return Ok(false);
        }
        self.mount_page(start)
    }

    fn mount_page(&mut self, start: u64) -> io::Result<bool> {
        let (page, size) = load_page(&mut self.file, start)?;
        self.page = page;
        self.start = start;
        self.saved_bytes = size;
        self.saved_revision = 0;
        Ok(true)
    }

    /// Commits the current page and streams the entire document to an independent writer.
    /// Unchanged ranges are copied byte-for-byte. Do not write to the source or an alias of it.
    ///
    /// # Errors
    /// Returns `WouldBlock` during IME preedit, and propagates read and write errors.
    /// A failed writer may contain a partial copy; publication is the caller's responsibility.
    pub fn write_to(&mut self, output: &mut impl Write) -> io::Result<()> {
        self.apply_page()?;
        self.file.write_to(output)
    }

    fn apply_page(&mut self) -> io::Result<()> {
        if self.page.composing() {
            return Err(io::Error::new(
                ErrorKind::WouldBlock,
                "page has an IME composition",
            ));
        }
        let revision = self.page.revision();
        if revision != self.saved_revision {
            let text = self.page.text();
            self.file
                .replace(self.start..self.start + self.saved_bytes, &text)?;
            self.saved_bytes = text.len() as u64;
            self.saved_revision = revision;
        }
        Ok(())
    }
}

fn page_start_near(file: &mut LargeTextEdit, byte: u64) -> io::Result<u64> {
    let base = byte.saturating_sub((PAGE_BYTES / 2) as u64);
    let mut window = vec![0; (byte - base) as usize + 1];
    file.read_at(base, &mut window)?;
    let head = &window[..window.len() - 1];
    if let Some(lf) = head.iter().rposition(|&value| value == b'\n') {
        return Ok(base + lf as u64 + 1);
    }
    if base == 0 {
        return Ok(0);
    }
    let mut back = window.iter().rev();
    if window.last() == Some(&b'\n') && head.last() == Some(&b'\r') {
        return Ok(byte - 1);
    }
    let continuation = back
        .by_ref()
        .take(4)
        .take_while(|&&value| value & 0xc0 == 0x80)
        .count();
    if continuation == 4 {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "no UTF-8 scalar boundary",
        ));
    }
    Ok(byte - continuation as u64)
}

fn load_page(file: &mut LargeTextEdit, start: u64) -> io::Result<(CodeEditor, u64)> {
    let remaining = file.len_bytes() - start;
    let mut bytes = vec![0; PAGE_BYTES];
    let text = file.read_utf8_at(start, &mut bytes)?;
    let (page, whole_lines) = if (text.len() as u64) == remaining {
        (text, true)
    } else if let Some(end) = text.rfind('\n') {
        (&text[..=end], true)
    } else {
        // A long logical line can span pages, but never split a UTF-8 scalar or CRLF.
        (text.strip_suffix('\r').unwrap_or(text), false)
    };
    if page.contains('\r') {
        let pairs = page.matches("\r\n").count();
        if page.bytes().filter(|&value| value == b'\r').count() != pairs
            || page.bytes().filter(|&value| value == b'\n').count() != pairs
        {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "mixed or bare CR in editable page",
            ));
        }
    }
    // shortcut: only the first page has known lexical context; carry lexer state across pages for full-file coloring.
    let editor = if start == 0 && whole_lines {
        CodeEditor::new_rust(page)
    } else {
        CodeEditor::new(page)
    };
    Ok((editor, page.len() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    use crate::components::TextCommand;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new(name: &str, bytes: &[u8]) -> io::Result<Self> {
            let path =
                std::env::temp_dir().join(format!("apex-code-page-{}-{name}", std::process::id()));
            let mut file = fs::File::create_new(&path)?;
            let fixture = Self(path);
            file.write_all(bytes)?;
            Ok(fixture)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn preserves_utf8_bom_crlf_and_untouched_tail_across_edited_pages() -> io::Result<()> {
        let header = "\u{feff}let first = 77;\r\n";
        let page_one = format!("{header}{}\r\n", "U".repeat(PAGE_BYTES - header.len() - 3));
        assert_eq!(page_one.len(), PAGE_BYTES - 1);
        let original = format!("{page_one}🦀\r\nthird\r\n");
        let source = Fixture::new("crlf", original.as_bytes())?;
        let mut disk = LargeCodeEditor::open_rust(&source.0)?;
        assert_eq!(disk.page_start(), 0);
        assert_eq!(disk.page().text(), page_one);
        let old = disk.page().clone();
        let replacement = page_one.replacen("77", "12345", 1);
        assert!(old.set_value(&replacement));
        assert!(disk.advance()?);
        assert_eq!(disk.page_start(), replacement.len() as u64);
        assert_eq!(disk.page().text(), "🦀\r\nthird\r\n");
        assert!(old.set_value("detached page text"));
        assert!(disk.page().set_value("🌟\r\nthird\r\n"));
        assert!(!disk.advance()?);
        let mut copy = Vec::new();
        disk.write_to(&mut copy)?;
        assert_eq!(copy, format!("{replacement}🌟\r\nthird\r\n").as_bytes());
        assert_eq!(fs::read(&source.0)?, original.as_bytes());
        Ok(())
    }

    #[test]
    fn refuses_mixed_line_endings_and_keeps_current_page_if_the_next_cannot_be_edited()
    -> io::Result<()> {
        let bad = Fixture::new("mixed", b"a\r\nb\nc\r")?;
        assert!(
            matches!(LargeCodeEditor::open_rust(&bad.0), Err(error) if error.kind() == ErrorKind::InvalidData)
        );
        // Split an overlong line just before CRLF; the page must not end with a lone CR.
        let mut original = vec![b'x'; PAGE_BYTES - 1];
        original.extend(b"\r\nb\nc\r");
        let source = Fixture::new("bad-next", &original)?;
        let mut disk = LargeCodeEditor::open_rust(&source.0)?;
        assert_eq!(disk.page().text().len(), PAGE_BYTES - 1);
        let page = disk.page().clone();
        assert!(page.set_value("界"));
        assert!(matches!(disk.advance(), Err(error) if error.kind() == ErrorKind::InvalidData));
        assert!(disk.page().same(&page));
        let mut copy = Vec::new();
        disk.write_to(&mut copy)?;
        assert_eq!(copy, "界\r\nb\nc\r".as_bytes());
        assert_eq!(fs::read(&source.0)?, original);
        Ok(())
    }

    #[test]
    fn byte_jumps_revisit_and_edit_both_ends_without_changing_source() -> io::Result<()> {
        let original = format!(
            "let first = 1;\n{}let last = 9;\n",
            "const BODY: u32 = 100;\n".repeat(10_000)
        );
        let source = Fixture::new("jump", original.as_bytes())?;
        let mut disk = LargeCodeEditor::open_rust(&source.0)?;
        assert!(
            disk.page()
                .set_value(&disk.page().text().replacen("first = 1", "first = 314", 1))
        );
        assert!(disk.seek_last_page()?);
        assert!(disk.page_start() >= (original.len() - PAGE_BYTES) as u64);
        assert!(disk.page().text().ends_with("let last = 9;\n"));
        assert!(!disk.seek_last_page()?);
        assert!(
            disk.page()
                .set_value(&disk.page().text().replace("last = 9", "last = 2"))
        );
        assert!(disk.seek_page_at(0)?);
        assert!(disk.page().text().starts_with("let first = 314;\n"));
        assert!(disk.seek_last_page()?);
        assert!(disk.page().text().ends_with("let last = 2;\n"));
        let mut copy = Vec::new();
        disk.write_to(&mut copy)?;
        let expected = original
            .replacen("first = 1", "first = 314", 1)
            .replace("last = 9", "last = 2");
        assert_eq!(copy, expected.as_bytes());
        assert_eq!(fs::read(&source.0)?, original.as_bytes());
        Ok(())
    }

    #[test]
    fn seeks_do_not_split_multibyte_scalars_or_crlf_inside_long_rows() -> io::Result<()> {
        let long = "x".repeat(PAGE_BYTES * 2);
        let unchanged = format!("{long}🙂\r\nlast\r\n");
        let source = Fixture::new("jump-long", unchanged.as_bytes())?;
        let mut disk = LargeCodeEditor::open_rust(&source.0)?;
        let offset = long.len() as u64;
        assert!(disk.seek_page_at(offset + 3)?);
        assert_eq!(disk.page_start(), offset);
        assert_eq!(disk.page().text(), "🙂\r\nlast\r\n");
        assert!(disk.seek_page_at(offset + 5)?);
        assert_eq!(disk.page_start(), offset + 4);
        assert_eq!(disk.page().text(), "\r\nlast\r\n");
        assert!(disk.seek_page_at(offset + 7)?);
        assert_eq!(disk.page_start(), offset + 6);
        assert_eq!(disk.page().text(), "last\r\n");
        assert!(
            matches!(disk.seek_page_at(u64::MAX), Err(error) if error.kind() == ErrorKind::InvalidInput)
        );
        assert_eq!(disk.page_start(), offset + 6);
        Ok(())
    }

    #[test]
    fn seek_can_repopulate_a_deleted_page_without_losing_following_bytes() -> io::Result<()> {
        let original = format!("{}\ntail\n", "x".repeat(PAGE_BYTES - 1));
        let source = Fixture::new("jump-empty-page", original.as_bytes())?;
        let mut disk = LargeCodeEditor::open_rust(&source.0)?;
        assert!(disk.page().set_value(""));
        assert!(disk.seek_page_at(0)?);
        assert_eq!(disk.page().text(), "tail\n");
        assert!(!disk.seek_last_page()?);
        assert!(disk.page().set_value(""));
        assert!(!disk.seek_page_at(0)?);
        assert!(!disk.seek_last_page()?);
        Ok(())
    }

    #[test]
    fn pending_ime_cannot_be_discarded_by_page_switch_or_written_out() -> io::Result<()> {
        let source = Fixture::new("ime", b"x")?;
        let mut disk = LargeCodeEditor::open_rust(&source.0)?;
        assert!(disk.page().command(
            TextCommand::Preedit {
                text: "中",
                cursor: Some((3, 3))
            },
            1,
            false
        ));
        assert!(matches!(disk.advance(), Err(error) if error.kind() == ErrorKind::WouldBlock));
        assert!(
            matches!(disk.seek_page_at(0), Err(error) if error.kind() == ErrorKind::WouldBlock)
        );
        assert!(
            matches!(disk.seek_last_page(), Err(error) if error.kind() == ErrorKind::WouldBlock)
        );
        let mut copy = Vec::new();
        assert!(
            matches!(disk.write_to(&mut copy), Err(error) if error.kind() == ErrorKind::WouldBlock)
        );
        assert!(copy.is_empty() && disk.page().composing());
        assert!(disk.page().command(TextCommand::Commit("中"), 1, false));
        disk.write_to(&mut copy)?;
        assert_eq!(copy, "中x".as_bytes());
        Ok(())
    }
}
