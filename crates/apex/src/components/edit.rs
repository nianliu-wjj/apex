use std::borrow::Cow;
use std::collections::VecDeque;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use apex::core::Rect;
use apex::text::{MAX_TEXT_BYTES, ShapedText, TextError, TextStyle, TextSystem};
use unicode_segmentation::UnicodeSegmentation;

const HISTORY_LIMIT: usize = 32;

/// A text editing action for the focused text input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextCommand<'a> {
    /// Inserts committed keyboard or clipboard text.
    Insert(&'a str),
    /// Deletes the selection or the preceding grapheme.
    Backspace,
    /// Deletes the selection or the following grapheme.
    Delete,
    /// Moves one grapheme toward the start of the value. `true` extends the selection.
    Previous(bool),
    /// Moves one grapheme toward the end of the value. `true` extends the selection.
    Next(bool),
    /// Moves to the start. `true` extends the selection.
    Start(bool),
    /// Moves to the end. `true` extends the selection.
    End(bool),
    /// Moves by a signed number of lines in a multiline editor, optionally extending selection.
    MoveLines {
        /// Negative for up, positive for down.
        lines: isize,
        /// Retains the selection anchor.
        extend: bool,
    },
    /// Moves by one viewport in a multiline editor.
    MovePage {
        /// `true` moves up.
        backward: bool,
        /// Retains the selection anchor.
        extend: bool,
    },
    /// Indents a multiline editor, or removes one indentation unit when `true`.
    Indent(bool),
    /// Selects all committed text.
    SelectAll,
    /// Restores the previous committed value and its selection.
    Undo,
    /// Restores the next committed value and its selection.
    Redo,
    /// Displays IME composition without emitting a change.
    Preedit {
        /// Composition text; an empty string removes the overlay.
        text: &'a str,
        /// The IME cursor range in UTF-8 bytes; `None` hides the caret.
        cursor: Option<(usize, usize)>,
    },
    /// Atomically replaces the selection with text committed by the IME.
    Commit(&'a str),
    /// Discards composition without changing the committed value or its selection.
    CancelComposition,
    /// Submits the committed value if the field has a submit handler and is not composing.
    Submit,
    /// Moves the active search suggestion (does not change the text selection).
    SearchStep {
        /// `true` selects the previous suggestion.
        backward: bool,
    },
    /// Clears a search field, or cancels the preedit if composition is active.
    SearchClear,
    /// Changes the draft of an editable spin button by one step.
    SpinStep {
        /// `true` decrements the value.
        backward: bool,
    },
    /// Moves an editable spin button to the start or end of its current range.
    SpinBoundary {
        /// `true` selects the end of the range.
        end: bool,
    },
    /// Discards a spin button draft, or cancels the active preedit first.
    SpinCancel,
}

type CommandHandler = Rc<dyn Fn(TextCommand<'_>) -> bool>;

pub(crate) struct Field {
    pub(crate) value: Rc<str>,
    pub(crate) on_change: Rc<dyn Fn(String)>,
    pub(crate) on_submit: Option<Rc<dyn Fn(String)>>,
    pub(crate) placeholder: Option<Rc<str>>,
    pub(crate) description: Option<Rc<str>>,
    pub(crate) on_command: Option<CommandHandler>,
    // None is a plain input; Some(true/false) is a masked/revealed password.
    pub(crate) obscured: Option<bool>,
}

impl Field {
    pub(crate) fn new(value: Rc<str>, on_change: impl Fn(String) + 'static) -> Self {
        Self {
            value,
            on_change: Rc::new(on_change),
            on_submit: None,
            placeholder: None,
            description: None,
            on_command: None,
            obscured: None,
        }
    }
}

pub(crate) struct DisplayText<'a> {
    pub(crate) text: Cow<'a, str>,
    source_offsets: Option<Vec<usize>>,
}

impl DisplayText<'_> {
    pub(crate) fn visual_byte(&self, byte: usize) -> usize {
        self.source_offsets.as_ref().map_or(byte, |offsets| {
            offsets.partition_point(|&offset| offset < byte)
        })
    }

    pub(crate) fn source_byte(&self, byte: usize) -> usize {
        self.source_offsets
            .as_ref()
            .map_or(byte, |offsets| offsets[byte.min(offsets.len() - 1)])
    }
}

pub(crate) struct Edit {
    pub(crate) field: Field,
    anchor: usize,
    caret: usize,
    preedit: Option<Preedit>,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    pub(crate) horizontal_offset: f32,
    pub(crate) cursor_rect: Option<Rect>,
    character_geometry_text: Rc<str>,
    character_positions: Vec<f32>,
    character_widths: Vec<f32>,
}

struct Snapshot {
    value: Rc<str>,
    anchor: usize,
    caret: usize,
}

#[derive(PartialEq, Eq)]
struct Preedit {
    text: Box<str>,
    cursor: Option<Range<usize>>,
}

impl Edit {
    pub(crate) fn new(field: Field) -> Self {
        let caret = field.value.len();
        Self {
            field,
            anchor: caret,
            caret,
            preedit: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            horizontal_offset: 0.0,
            cursor_rect: None,
            character_geometry_text: Rc::from(""),
            character_positions: Vec::new(),
            character_widths: Vec::new(),
        }
    }

    pub(crate) const fn anchor_byte(&self) -> usize {
        self.anchor
    }

    pub(crate) const fn caret_byte(&self) -> usize {
        self.caret
    }

    /// 缓存已提交文本每个字素集群的真实整形 x 坐标与宽度（供 AccessKit 字符几何查询）。
    pub(crate) fn update_character_geometry(&mut self, shaped: &apex::text::ShapedText) {
        if self.composing() || self.field.obscured.is_some() {
            return;
        }
        let text = &self.field.value;
        let mut positions = Vec::new();
        let mut widths = Vec::new();
        let mut cursor_x = 0.0_f32;
        for (byte_start, grapheme) in text.grapheme_indices(true) {
            let byte_end = byte_start + grapheme.len();
            if u8::try_from(grapheme.len()).is_ok() {
                let (x, w) = measure_span(shaped, byte_start, byte_end, cursor_x);
                positions.push(x);
                widths.push(w);
                cursor_x = x + w;
            } else {
                // 超长字素按 AccessKit 的 u8 长度切分逻辑拆成各 UTF-8 标量分别测距。
                let mut offset = byte_start;
                for ch in grapheme.chars() {
                    let next = offset + ch.len_utf8();
                    let (x, w) = measure_span(shaped, offset, next, cursor_x);
                    positions.push(x);
                    widths.push(w);
                    cursor_x = x + w;
                    offset = next;
                }
            }
        }
        self.character_geometry_text = Rc::clone(text);
        self.character_positions = positions;
        self.character_widths = widths;
    }

    /// 仅当缓存与当前已提交文本完全一致时返回各字符逻辑 x 坐标和宽度。
    pub(crate) fn character_geometry(&self) -> Option<(&[f32], &[f32])> {
        if self.field.obscured.is_none() && self.character_geometry_text == self.field.value {
            Some((&self.character_positions, &self.character_widths))
        } else {
            None
        }
    }

    pub(crate) fn sync_field(&mut self, field: Field) -> bool {
        let kind_changed = self.field.obscured.is_some() != field.obscured.is_some();
        let value_changed = self.field.value != field.value;
        let appearance_changed =
            self.field.obscured != field.obscured || self.field.placeholder != field.placeholder;
        self.field = field;
        if kind_changed {
            self.character_geometry_text = Rc::from("");
            self.cursor_rect = None;
        }
        if value_changed || kind_changed {
            self.preedit = None;
            self.undo.clear();
            self.redo.clear();
            let caret = at_or_after(&self.field.value, self.caret);
            self.place_caret(caret, false);
        }
        value_changed || appearance_changed
    }

    pub(crate) fn cancel(&mut self) -> bool {
        self.preedit.take().is_some()
    }

    pub(crate) const fn composing(&self) -> bool {
        self.preedit.is_some()
    }

    pub(crate) fn place_caret(&mut self, byte: usize, extend: bool) -> bool {
        let old = (self.anchor, self.caret);
        self.caret = at_or_after(&self.field.value, byte);
        if !extend {
            self.anchor = self.caret;
        }
        old != (self.anchor, self.caret)
    }

    pub(crate) fn set_selection(&mut self, anchor: usize, caret: usize) -> bool {
        let value = &self.field.value;
        if self.composing() || !value.is_char_boundary(anchor) || !value.is_char_boundary(caret) {
            return false;
        }
        let old = (self.anchor, self.caret);
        self.place_caret(anchor, false);
        self.place_caret(caret, true);
        old != (self.anchor, self.caret)
    }

    pub(crate) fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub(crate) fn shape_display(
        &self,
        text: &mut TextSystem,
        style: TextStyle<'_>,
    ) -> Result<(DisplayText<'_>, Arc<ShapedText>), TextError> {
        let display = self.display();
        let shaped = if self.field.obscured == Some(false) {
            text.shape_uncached(&display.text, style, None)?
        } else {
            text.shape(&display.text, style, None)?
        };
        Ok((display, shaped))
    }

    pub(crate) fn display(&self) -> DisplayText<'_> {
        let value = self.composed_text();
        if self.field.obscured != Some(true) {
            return DisplayText {
                text: value,
                source_offsets: None,
            };
        }
        let source_offsets: Vec<usize> = value
            .grapheme_indices(true)
            .map(|(byte, _)| byte)
            .chain([value.len()])
            .collect();
        // One byte per grapheme keeps masks within the same byte budget as the value.
        DisplayText {
            text: Cow::Owned("*".repeat(source_offsets.len() - 1)),
            source_offsets: Some(source_offsets),
        }
    }

    fn composed_text(&self) -> Cow<'_, str> {
        if let Some(preedit) = &self.preedit {
            let mut value = self.field.value.to_string();
            value.replace_range(self.selection(), &preedit.text);
            Cow::Owned(value)
        } else {
            Cow::Borrowed(&self.field.value)
        }
    }

    pub(crate) fn displayed_cursor(&self) -> Option<usize> {
        match &self.preedit {
            Some(preedit) => Some(self.selection().start + preedit.cursor.as_ref()?.end),
            None => Some(self.caret),
        }
    }

    pub(crate) fn decoration_range(&self) -> Range<usize> {
        let selection = self.selection();
        self.preedit.as_ref().map_or(selection.clone(), |preedit| {
            selection.start..selection.start + preedit.text.len()
        })
    }

    pub(crate) fn apply(&mut self, command: TextCommand<'_>) -> bool {
        let range = self.selection();
        match command {
            TextCommand::CancelComposition | TextCommand::Preedit { text: "", .. } => self.cancel(),
            TextCommand::SearchClear | TextCommand::SpinCancel if self.composing() => self.cancel(),
            TextCommand::Preedit { text, cursor } => {
                if !valid_text(text, self.insertion_budget(&range)) {
                    return false;
                }
                let cursor = cursor.and_then(|(start, end)| {
                    (text.is_char_boundary(start) && text.is_char_boundary(end))
                        .then_some(start.min(end)..start.max(end))
                });
                let next = Some(Preedit {
                    text: text.into(),
                    cursor,
                });
                if self.preedit == next {
                    return false;
                }
                self.preedit = next;
                true
            }
            TextCommand::Commit(text) => self.cancel() | self.insert(range, text),
            _ if self.composing() => false,
            TextCommand::SearchStep { .. }
            | TextCommand::SearchClear
            | TextCommand::SpinStep { .. }
            | TextCommand::SpinBoundary { .. }
            | TextCommand::SpinCancel => self
                .field
                .on_command
                .as_ref()
                .is_some_and(|apply| apply(command)),
            TextCommand::Submit => self.field.on_submit.as_ref().is_some_and(|submit| {
                submit(self.field.value.to_string());
                true
            }),
            TextCommand::Insert(text) => self.insert(range, text),
            TextCommand::Undo => self.restore(false),
            TextCommand::Redo => self.restore(true),
            TextCommand::Backspace => {
                let start = if range.is_empty() {
                    self.previous()
                } else {
                    range.start
                };
                self.replace(start..range.end, "")
            }
            TextCommand::Delete => {
                let end = if range.is_empty() {
                    self.next()
                } else {
                    range.end
                };
                self.replace(range.start..end, "")
            }
            // shortcut: arrows follow logical graphemes; use visual cursor affinities for bidi navigation.
            TextCommand::Previous(extend) => self.place_caret(
                if extend || range.is_empty() {
                    self.previous()
                } else {
                    range.start
                },
                extend,
            ),
            TextCommand::Next(extend) => self.place_caret(
                if extend || range.is_empty() {
                    self.next()
                } else {
                    range.end
                },
                extend,
            ),
            TextCommand::Start(extend) => self.place_caret(0, extend),
            TextCommand::End(extend) => self.place_caret(self.field.value.len(), extend),
            TextCommand::MoveLines { .. }
            | TextCommand::MovePage { .. }
            | TextCommand::Indent(_) => false,
            TextCommand::SelectAll => {
                let old = (self.anchor, self.caret);
                self.anchor = 0;
                self.caret = self.field.value.len();
                old != (self.anchor, self.caret)
            }
        }
    }

    pub(crate) fn set_value(&mut self, value: &str) -> bool {
        !self.composing()
            && &*self.field.value != value
            && valid_text(value, MAX_TEXT_BYTES)
            && self.replace(0..self.field.value.len(), value)
    }

    fn insertion_budget(&self, removed: &Range<usize>) -> usize {
        MAX_TEXT_BYTES - (self.field.value.len() - removed.len())
    }

    fn insert(&mut self, range: Range<usize>, text: &str) -> bool {
        !text.is_empty()
            && valid_text(text, self.insertion_budget(&range))
            && self.replace(range, text)
    }

    fn replace(&mut self, range: Range<usize>, text: &str) -> bool {
        let end = range.start + text.len();
        let Some(replaced) = self.field.value.get(range.clone()) else {
            return false;
        };
        if replaced == text {
            return self.place_caret(end, false);
        }
        let mut value = self.field.value.to_string();
        value.replace_range(range, text);
        // shortcut: one snapshot per command; coalesce consecutive typing if an editor needs it.
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(self.snapshot());
        self.redo.clear();
        self.field.value = Rc::from(value.as_str());
        self.place_caret(end, false);
        (self.field.on_change)(value);
        true
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            value: Rc::clone(&self.field.value),
            anchor: self.anchor,
            caret: self.caret,
        }
    }

    fn restore(&mut self, redo: bool) -> bool {
        let snapshot = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        let Some(snapshot) = snapshot else {
            return false;
        };
        if redo {
            self.undo.push_back(self.snapshot());
        } else {
            self.redo.push(self.snapshot());
        }
        self.field.value = snapshot.value;
        self.anchor = snapshot.anchor;
        self.caret = snapshot.caret;
        (self.field.on_change)(self.field.value.to_string());
        true
    }

    fn previous(&self) -> usize {
        self.field
            .value
            .grapheme_indices(true)
            .take_while(|(index, _)| *index < self.caret)
            .last()
            .map_or(0, |(index, _)| index)
    }

    fn next(&self) -> usize {
        at_or_after(&self.field.value, self.caret + 1)
    }
}

fn measure_span(
    shaped: &apex::text::ShapedText,
    start: usize,
    end: usize,
    fallback_x: f32,
) -> (f32, f32) {
    if let Some(rect) = shaped.selection(start..end).into_iter().next() {
        let [left, _, right, _] = rect.edges();
        let width = (right - left).max(0.0);
        if left.is_finite() && width.is_finite() {
            return (left, width);
        }
    }
    let start_x = shaped
        .caret(start)
        .map_or(fallback_x, |rect| rect.edges()[0]);
    let end_x = shaped.caret(end).map_or(start_x, |rect| rect.edges()[0]);
    (start_x.min(end_x), (end_x - start_x).abs())
}

pub(crate) fn valid_text(text: &str, limit: usize) -> bool {
    text.len() <= limit
        && !text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

fn at_or_after(text: &str, byte: usize) -> usize {
    text.grapheme_indices(true)
        .find(|(index, _)| *index >= byte)
        .map_or(text.len(), |(index, _)| index)
}
