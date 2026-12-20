//! The windowed code editor uses the same transaction state for pointer, keyboard and IME input.

use std::borrow::Cow;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use apex::core::{Point, Rect, Rgba};
use apex::editor::{
    Change, ChangeSet, DecorationSet, EditorState, LineEnding, Rope, Selection, SelectionRange,
    Transaction, detect_line_ending, highlight_rust,
};
use apex::text::{ShapedText, TextStyle, TextSystem};

use crate::components::{ColorToken, Direction, Element, TextCommand, Theme, UiError};

pub(crate) const LINE_HEIGHT: f32 = 22.0;
const FONT_SIZE: f32 = 14.0;
const WINDOW_BYTES: usize = 1024;
const SYNTAX_BYTES: usize = 64 * 1024;
const INDENT: &str = "    ";

/// A retained multiline editor with a virtual line gutter, rope transactions and native IME.
/// Store this handle above its view so that re-rendering or changing themes doesn't reset edits.
#[derive(Clone)]
pub struct CodeEditor(Rc<RefCell<Document>>);

/// Caret and selection in the committed, LF-normalized document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, apex_macros::Getter)]
pub struct CodeEditorStatus {
    /// One-based logical line.
    line: usize,
    /// One-based Unicode scalar column (not a UTF-8 byte offset).
    column: usize,
    /// The selection's stable end, in UTF-8 bytes.
    anchor: usize,
    /// The active end, in UTF-8 bytes.
    head: usize,
}

pub(crate) struct EditorView {
    pub(crate) model: CodeEditor,
    pub(crate) read_only: bool,
    pub(crate) reveal: bool,
}

struct Document {
    state: EditorState,
    ending: LineEnding,
    left_byte: usize,
    goal_column: Option<usize>,
    hide_preedit_caret: bool,
    syntax: Option<RustSyntax>,
}

#[derive(Default)]
struct RustSyntax {
    revision: Option<u64>,
    tokens: DecorationSet,
}

impl CodeEditor {
    /// Starts with a UTF-8 document; remembers CRLF for subsequent export.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self(Rc::new(RefCell::new(Document {
            state: EditorState::new(&normalized(text)),
            ending: detect_line_ending(text),
            left_byte: 0,
            goal_column: None,
            hide_preedit_caret: false,
            syntax: None,
        })))
    }

    /// Starts with Rust lexical coloring (keywords, strings, numbers, and comments).
    /// Coloring is limited to a UTF-8 prefix of at most 64 KiB; editing beyond it is unchanged.
    #[must_use]
    pub fn new_rust(text: &str) -> Self {
        let editor = Self::new(text);
        editor.0.borrow_mut().syntax = Some(RustSyntax::default());
        editor
    }

    /// Builds a labelled editor. Set a definite height on the returned viewport.
    pub fn view(&self, label: impl Into<Rc<str>>, read_only: bool) -> Element {
        let label = label.into();
        Element::code_editor_view(self.clone(), label, read_only)
            .height(220.0)
            .direction(Direction::Ltr)
            .background_token(ColorToken::Canvas)
            .scrollbar(true)
    }

    /// Exports committed text with the original line-ending convention. O(document bytes).
    #[must_use]
    pub fn text(&self) -> String {
        let doc = self.0.borrow();
        let text = doc.state.doc().to_string_owned();
        match doc.ending {
            LineEnding::Lf => text,
            LineEnding::CrLf => text.replace('\n', "\r\n"),
        }
    }

    /// Returns committed line/column and the logical selection (never includes IME preedit).
    #[must_use]
    pub fn status(&self) -> CodeEditorStatus {
        let doc = self.0.borrow();
        let selection = doc.state.selection().primary();
        let (anchor, head) = (selection.anchor(), selection.head());
        let line = doc.line_at(head);
        CodeEditorStatus {
            line: line + 1,
            column: doc
                .state
                .doc()
                .char_count(doc.line(line).start..head)
                .unwrap_or_default()
                + 1,
            anchor,
            head,
        }
    }

    pub(crate) fn revision(&self) -> u64 {
        self.0.borrow().state.revision()
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn set_value(&self, value: &str) -> bool {
        let mut doc = self.0.borrow_mut();
        let end = doc.state.doc().len_bytes();
        let Some(next) = doc.replace(0..end, &normalized(value)) else {
            return false;
        };
        doc.state = next;
        doc.goal_column = None;
        true
    }

    pub(crate) fn line_count(&self) -> usize {
        self.0.borrow().state.doc().len_lines()
    }

    pub(crate) fn caret_line(&self) -> usize {
        let doc = self.0.borrow();
        doc.line_at(doc.state.selection().primary().head())
    }

    pub(crate) fn composing(&self) -> bool {
        self.0.borrow().state.ime().is_some()
    }

    pub(crate) fn selection(&self) -> SelectionRange {
        self.0.borrow().state.selection().primary()
    }

    pub(crate) fn copy_selection(&self) -> Option<String> {
        let doc = self.0.borrow();
        let range = doc.state.selection().primary();
        (!range.is_empty())
            .then(|| {
                doc.state
                    .doc()
                    .slice_to_string(range.from()..range.to())
                    .ok()
            })
            .flatten()
    }

    pub(crate) fn select(&self, anchor: usize, head: usize) -> bool {
        let mut doc = self.0.borrow_mut();
        if doc.state.ime().is_some() {
            return false;
        }
        doc.goal_column = None;
        doc.select(SelectionRange::new(anchor, head))
    }

    pub(crate) fn command(&self, command: TextCommand<'_>, page: usize, read_only: bool) -> bool {
        self.0.borrow_mut().command(command, page, read_only)
    }

    pub(crate) fn committed_window(&self, line: usize) -> (usize, String) {
        let doc = self.0.borrow();
        let range = doc.window(line, doc.left_byte);
        let start = range.start;
        let mut value = doc
            .state
            .doc()
            .slice_to_string(range.clone())
            .unwrap_or_default();
        if range.end == doc.line(line).end && line + 1 < doc.state.doc().len_lines() {
            value.push('\n');
        }
        (start, value)
    }

    pub(crate) fn reveal_horizontal(
        &self,
        width: f64,
        text: &mut TextSystem,
    ) -> Result<(), UiError> {
        let mut doc = self.0.borrow_mut();
        let head = doc.state.selection().primary().head();
        let line = doc.line_at(head);
        let available = (width - f64::from(gutter(doc.state.doc().len_lines())) - 9.0).max(1.0);
        let line_start = doc.line(line).start;
        let relative = head - line_start;
        let current = doc.visual(line, doc.left_byte);
        let caret_x = |window: &LineWindow, shape: &ShapedText| {
            shape
                .caret(window.caret.unwrap_or(head.saturating_sub(window.start)))
                .map_or(0.0, |r| f64::from(r.edges()[0]))
        };
        if (current.start..=current.end).contains(&head)
            && caret_x(&current, shape(text, &current.text)?.as_ref()) < available
        {
            return Ok(());
        }
        let guess = relative.saturating_sub(WINDOW_BYTES / 2);
        let candidate = doc.visual(line, guess);
        let shaped = shape(text, &candidate.text)?;
        let x = caret_x(&candidate, &shaped);
        let shift = if x <= available {
            0
        } else {
            shaped
                .byte_at(Point::new(x - available * 0.75, 1.0))
                .unwrap_or_default()
        };
        doc.left_byte = (candidate.start - line_start + shift).min(relative);
        Ok(())
    }

    pub(crate) fn point_byte(
        &self,
        text: &mut TextSystem,
        index: usize,
        x: f64,
    ) -> Result<usize, UiError> {
        let doc = self.0.borrow();
        let window = doc.visual(index, doc.left_byte);
        let x = x - f64::from(gutter(doc.state.doc().len_lines()) + 6.0);
        let offset = if x < 0.0 {
            0
        } else {
            shape(text, &window.text)?
                .byte_at(Point::new(x, 3.0))
                .unwrap_or_default()
        };
        let byte = window.start + offset;
        Ok(doc
            .state
            .doc()
            .floor_grapheme_boundary(byte)
            .unwrap_or(byte))
    }

    pub(crate) fn visual(&self, index: usize) -> LineWindow {
        let doc = self.0.borrow();
        doc.visual(index, doc.left_byte)
    }

    pub(crate) fn foregrounds(
        &self,
        window: &LineWindow,
        theme: Theme,
    ) -> Vec<(Range<usize>, Rgba)> {
        let mut doc = self.0.borrow_mut();
        let Document { state, syntax, .. } = &mut *doc;
        syntax
            .as_mut()
            .map_or_else(Vec::new, |syntax| syntax.foregrounds(state, window, theme))
    }
}

impl RustSyntax {
    fn foregrounds(
        &mut self,
        state: &EditorState,
        window: &LineWindow,
        theme: Theme,
    ) -> Vec<(Range<usize>, Rgba)> {
        if window.start >= SYNTAX_BYTES || window.start == window.end {
            return Vec::new();
        }
        if self.revision != Some(state.revision()) {
            let rope = state.doc();
            let end = boundary(rope, rope.len_bytes().min(SYNTAX_BYTES));
            let mut prefix = rope.slice_to_string(0..end).unwrap_or_default();
            // shortcut: color only the bounded prefix, until a disk-backed incremental lexer is wired.
            // Don't color an incomplete token on the last line at the budget boundary.
            if end < rope.len_bytes() {
                prefix.truncate(prefix.rfind('\n').map_or(0, |byte| byte + 1));
            }
            self.tokens = highlight_rust(&prefix);
            self.revision = Some(state.revision());
        }
        let tokens = self.tokens.items();
        let first = tokens.partition_point(|token| token.end() <= window.start);
        let mut result = Vec::new();
        for token in tokens[first..]
            .iter()
            .take_while(|token| token.start() < window.end)
        {
            let shade = match token.tag() {
                "keyword" => ColorToken::Info,
                "comment" => ColorToken::TextSecondary,
                "string" => ColorToken::Success,
                "number" => ColorToken::Warning,
                _ => continue,
            };
            let color = theme.color(shade).into();
            let start = token.start().max(window.start) - window.start;
            let end = token.end().min(window.end) - window.start;
            let (split, shift) = if window.preedit.is_empty() {
                (end, 0)
            } else {
                (window.preedit.start, window.preedit.len())
            };
            if start < end.min(split) {
                result.push((start..end.min(split), color));
            }
            if start.max(split) < end {
                result.push((start.max(split) + shift..end + shift, color));
            }
        }
        result
    }
}

impl Document {
    fn line_at(&self, offset: usize) -> usize {
        self.state.doc().byte_to_line(offset).unwrap_or_default()
    }

    fn line(&self, index: usize) -> Range<usize> {
        let rope = self.state.doc();
        let start = rope.line_to_byte(index).unwrap_or(rope.len_bytes());
        let end = rope
            .line_to_byte(index + 1)
            .map_or(rope.len_bytes(), |byte| byte - 1);
        start..end
    }

    fn select(&mut self, range: SelectionRange) -> bool {
        if self.state.selection().primary() == range
            || !self.state.doc().is_char_boundary(range.anchor())
            || !self.state.doc().is_char_boundary(range.head())
        {
            return false;
        }
        self.state = self.state.clone().with_selection(Selection::single(range));
        true
    }

    fn command(&mut self, command: TextCommand<'_>, page: usize, read_only: bool) -> bool {
        use TextCommand as C;
        if self.state.ime().is_some()
            && !matches!(
                command,
                C::Commit(_) | C::Preedit { .. } | C::CancelComposition
            )
        {
            return false;
        }
        let selection = self.state.selection().primary();
        let head = selection.head();
        let current_line = self.line_at(head);
        let rope = self.state.doc();
        if !matches!(command, C::MoveLines { .. } | C::MovePage { .. }) {
            self.goal_column = None;
        }
        let motion = |byte, extend| {
            SelectionRange::new(if extend { selection.anchor() } else { byte }, byte)
        };
        match command {
            C::Previous(extend) | C::Next(extend) => {
                let backward = matches!(command, C::Previous(_));
                let target = if !extend && !selection.is_empty() {
                    if backward {
                        selection.from()
                    } else {
                        selection.to()
                    }
                } else {
                    rope.adjacent_grapheme(head, backward).unwrap_or(head)
                };
                return self.select(motion(target, extend));
            }
            C::Start(extend) => return self.select(motion(self.line(current_line).start, extend)),
            C::End(extend) => return self.select(motion(self.line(current_line).end, extend)),
            C::MoveLines { extend, .. } | C::MovePage { extend, .. } => {
                let step = match command {
                    C::MoveLines { lines, .. } => lines,
                    C::MovePage { backward, .. } => (page as isize) * if backward { -1 } else { 1 },
                    _ => 0,
                };
                let target = current_line
                    .saturating_add_signed(step)
                    .min(rope.len_lines() - 1);
                if target == current_line {
                    return false;
                }
                let column = self.goal_column.unwrap_or_else(|| {
                    rope.char_count(self.line(current_line).start..head)
                        .unwrap_or_default()
                });
                self.goal_column = Some(column);
                return self.select(motion(
                    rope.byte_at_char(self.line(target), column)
                        .and_then(|byte| rope.floor_grapheme_boundary(byte))
                        .unwrap_or(head),
                    extend,
                ));
            }
            C::SelectAll => return self.select(SelectionRange::new(0, rope.len_bytes())),
            C::CancelComposition => {
                if self.state.ime().is_none() {
                    return false;
                }
                self.state = self.state.set_ime_preedit("", 0);
                return true;
            }
            _ => {}
        }
        if read_only {
            return false;
        }
        let range = selection.from()..selection.to();
        let next = match command {
            C::Insert(text) | C::Commit(text) => self.replace(range, &normalized(text)),
            C::Submit => self.replace(range, "\n"),
            C::Backspace | C::Delete => {
                let range = if range.is_empty() {
                    let Some(start) = rope.floor_grapheme_boundary(head) else {
                        return false;
                    };
                    if start < head {
                        start..rope.adjacent_grapheme(head, false).unwrap_or(head)
                    } else {
                        let Some(byte) =
                            rope.adjacent_grapheme(head, matches!(command, C::Backspace))
                        else {
                            return false;
                        };
                        byte.min(head)..byte.max(head)
                    }
                } else {
                    range
                };
                self.replace(range, "")
            }
            C::Preedit { text, cursor } => {
                let end = text.floor_char_boundary(text.len().min(WINDOW_BYTES));
                let text = &text[..end];
                let cursor_byte =
                    text.floor_char_boundary(cursor.map_or(0, |range| range.1).min(text.len()));
                let next = self.state.set_ime_preedit(text, cursor_byte);
                if next.ime() == self.state.ime() && self.hide_preedit_caret == cursor.is_none() {
                    return false;
                }
                self.hide_preedit_caret = cursor.is_none();
                Some(next)
            }
            C::Indent(false) if selection.is_empty() => self.replace(range, INDENT),
            C::Indent(backward) => self.indent(selection, backward),
            C::Undo => self.state.undo().ok().flatten(),
            C::Redo => self.state.redo().ok().flatten(),
            _ => None,
        };
        if let Some(next) = next {
            self.state = next;
            return true;
        }
        false
    }

    fn replace(&self, range: Range<usize>, text: &str) -> Option<EditorState> {
        if range.is_empty() && text.is_empty() {
            return self
                .state
                .ime()
                .is_some()
                .then(|| self.state.set_ime_preedit("", 0));
        }
        let selection = Selection::single(SelectionRange::caret(range.start + text.len()));
        let change = Change::new(range.start, range.end, text).ok()?;
        let changes = ChangeSet::new(self.state.doc().len_bytes(), vec![change]).ok()?;
        self.state
            .apply(Transaction::new(changes).with_selection(selection))
            .ok()
    }

    fn indent(&self, selection: SelectionRange, backward: bool) -> Option<EditorState> {
        let rope = self.state.doc();
        let first = self.line_at(selection.from());
        let last = self.line_at(selection.to());
        let last = if last > first && self.line(last).start == selection.to() {
            last - 1
        } else {
            last
        };
        let mut changes = Vec::new();
        for line in first..=last {
            let range = self.line(line);
            let start = range.start;
            if backward {
                let end = boundary(rope, (start + INDENT.len()).min(range.end));
                let prefix = rope.slice_to_string(start..end).ok()?;
                let remove = if prefix.starts_with('\t') {
                    1
                } else {
                    prefix.bytes().take_while(|&b| b == b' ').count()
                };
                if remove != 0 {
                    changes.push(Change::new(start, start + remove, "").ok()?);
                }
            } else {
                changes.push(Change::new(start, start, INDENT).ok()?);
            }
        }
        (!changes.is_empty())
            .then(|| {
                self.state
                    .apply(Transaction::new(
                        ChangeSet::new(rope.len_bytes(), changes).ok()?,
                    ))
                    .ok()
            })
            .flatten()
    }

    fn window(&self, index: usize, left_byte: usize) -> Range<usize> {
        let rope = self.state.doc();
        let line = self.line(index);
        let start = boundary(rope, line.start.saturating_add(left_byte).min(line.end));
        start..boundary(rope, (start + WINDOW_BYTES).min(line.end))
    }

    fn visual(&self, index: usize, left_byte: usize) -> LineWindow {
        let rope = self.state.doc();
        let range = self.window(index, left_byte);
        let mut value = rope.slice_to_string(range.clone()).unwrap_or_default();
        let selected = self.state.selection().primary();
        let local = |byte: usize| byte.clamp(range.start, range.end) - range.start;
        let mut selection = local(selected.from())..local(selected.to());
        let current = index == self.line_at(selected.head());
        let mut caret = (current && (range.start..=range.end).contains(&selected.head()))
            .then(|| local(selected.head()));
        let mut preedit = 0..0;
        if let Some(ime) = self.state.ime()
            && let Some(at) = caret
        {
            let text = ime.preedit();
            value.insert_str(at, text);
            preedit = at..at + text.len();
            if selection.start >= at {
                selection.start += text.len();
            }
            if selection.end > at {
                selection.end += text.len();
            }
            caret = (!self.hide_preedit_caret).then_some(at + ime.cursor_in_preedit());
        }
        LineWindow {
            start: range.start,
            end: range.end,
            text: value,
            selection,
            preedit,
            caret,
            current,
            selects_newline: range.end == self.line(index).end
                && range.end < rope.len_bytes()
                && selected.from() <= range.end
                && range.end < selected.to(),
        }
    }
}

pub(crate) struct LineWindow {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) text: String,
    pub(crate) selection: Range<usize>,
    pub(crate) preedit: Range<usize>,
    pub(crate) caret: Option<usize>,
    pub(crate) current: bool,
    pub(crate) selects_newline: bool,
}

pub(crate) struct EditorLine {
    pub(crate) model: CodeEditor,
    pub(crate) index: usize,
    pub(crate) candidate: Option<Rect>,
}

pub(crate) fn gutter(lines: usize) -> f32 {
    (16.0 + (lines.max(1).ilog10() + 1) as f32 * 9.0).max(42.0)
}

pub(crate) fn shape(
    text: &mut TextSystem,
    value: &str,
) -> Result<std::sync::Arc<ShapedText>, UiError> {
    Ok(text.shape(value, style(), None)?)
}

pub(crate) fn style() -> TextStyle<'static> {
    TextStyle::default()
        .with_size(FONT_SIZE)
        .with_family(Some("monospace"))
}

fn boundary(rope: &Rope, mut byte: usize) -> usize {
    while !rope.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}

fn normalized(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_spans_are_clipped_to_the_window_and_skip_uncommitted_ime() {
        let source = format!("/*\r\n前{}\r\n*/", "i".repeat(WINDOW_BYTES + 100));
        let editor = CodeEditor::new_rust(&source);
        editor.0.borrow_mut().left_byte = "前".len();
        assert!(editor.select(7, 7)); // After the first i, in LF-normalized UTF-8 bytes.
        assert!(editor.command(
            TextCommand::Preedit {
                text: "中",
                cursor: Some((3, 3))
            },
            1,
            false,
        ));
        let window = editor.visual(1);
        assert_eq!(window.preedit, 1..4);
        assert_eq!(window.text.get(window.preedit.clone()), Some("中"));
        assert_eq!(window.caret, Some(4));
        assert_eq!(editor.text(), source);
        let comment = Theme::LIGHT.color(ColorToken::TextSecondary).into();
        assert_eq!(
            editor.foregrounds(&window, Theme::LIGHT),
            vec![(0..1, comment), (4..WINDOW_BYTES + 3, comment)],
        );
    }

    #[test]
    fn rust_coloring_does_not_read_or_color_a_partial_line_at_the_prefix_limit() {
        let rows = SYNTAX_BYTES / 10;
        let source = format!("{}let b = 9;\nlet c = 1;", "let a = 2\n".repeat(rows));
        let editor = CodeEditor::new_rust(&source);
        assert!(
            !editor
                .foregrounds(&editor.visual(rows - 1), Theme::LIGHT)
                .is_empty()
        );
        assert!(
            editor
                .foregrounds(&editor.visual(rows), Theme::LIGHT)
                .is_empty()
        );
        assert!(
            editor
                .foregrounds(&editor.visual(rows + 1), Theme::LIGHT)
                .is_empty()
        );
    }
}
