//! 编辑器命令注册表与快捷键路由（对齐 Fluent-Qt `EditingCommandRouter` 与 Floem 编辑器命令，见 §6.9.1(2)）。
//!
//! 统一封装 `Cut / Copy / Paste / SelectAll / SelectLine / DeleteLine / DuplicateLine /
//! MoveLineUp / MoveLineDown / ToggleComment / Indent / Outdent / Find / Replace`，
//! 并直接作用于不可变快照 [`EditorState`]（产生原子 [`Transaction`] 事务，支持完整撤销/重做）。

use std::collections::HashMap;

use crate::editor::changeset::{Change, ChangeSet};
use crate::editor::error::EditorError;
use crate::editor::state::{EditorState, Selection, SelectionRange, Transaction};

/// 标准编辑器命令枚举（见 §6.9.1(2)）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditCommand {
    /// 剪切选中文本。
    Cut,
    /// 复制选中文本。
    Copy,
    /// 粘贴文本（需宿主提供剪贴板载荷）。
    Paste,
    /// 全选文档。
    SelectAll,
    /// 选中光标所在整行。
    SelectLine,
    /// 删除光标所在整行。
    DeleteLine,
    /// 向下复制光标所在整行。
    DuplicateLine,
    /// 将当前行与上一行交换。
    MoveLineUp,
    /// 将当前行与下一行交换。
    MoveLineDown,
    /// 切换行注释（`// `）。
    ToggleComment,
    /// 增加缩进（2 空格）。
    Indent,
    /// 减少缩进（最多移除 2 空格或 1 Tab）。
    Outdent,
    /// 触发查找条。
    Find,
    /// 触发查找替换条。
    Replace,
}

/// 轻量平台无关修饰键位掩码（`Primary` 在 macOS 映射 Cmd、Windows/Linux 映射 Ctrl）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyMod {
    primary: bool,
    alt: bool,
    shift: bool,
}

impl KeyMod {
    /// 构造修饰键组合。
    #[must_use]
    pub const fn new(primary: bool, alt: bool, shift: bool) -> Self {
        Self {
            primary,
            alt,
            shift,
        }
    }

    /// 是否按下主修饰键（Ctrl / Cmd）。
    #[must_use]
    pub const fn primary(&self) -> bool {
        self.primary
    }

    /// 是否按下 Alt / Option。
    #[must_use]
    pub const fn alt(&self) -> bool {
        self.alt
    }

    /// 是否按下 Shift。
    #[must_use]
    pub const fn shift(&self) -> bool {
        self.shift
    }
}

/// 单步编辑器快捷键绑定键。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EditorChord {
    mods: KeyMod,
    key: String,
}

impl EditorChord {
    /// 创建快捷键。
    #[must_use]
    pub fn new(mods: KeyMod, key: impl Into<String>) -> Self {
        Self {
            mods,
            key: key.into().to_ascii_lowercase(),
        }
    }

    /// 修饰键组合。
    #[must_use]
    pub const fn mods(&self) -> KeyMod {
        self.mods
    }

    /// 规范化按键名。
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
}

/// 命令派发执行结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchOutcome {
    /// 已通过事务原地更新编辑器状态。
    Applied,
    /// 产出待写入系统剪贴板的文本（Cut/Copy）。
    ClipboardWrite(String),
    /// 需宿主打开查找或替换面板。
    OpenPanel(EditCommand),
    /// 未匹配任何已注册命令。
    Unhandled,
}

/// 编辑器命令路由器（支持默认键位与自定义覆盖）。
#[derive(Debug, Clone)]
pub struct EditingRouter {
    bindings: HashMap<EditorChord, EditCommand>,
}

impl Default for EditingRouter {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl EditingRouter {
    /// 创建空路由器。
    #[must_use]
    pub fn empty() -> Self {
        Self {
            bindings: HashMap::new(),
        }
    }

    /// 创建包含默认桌面编辑器快捷键的路由器（见 §6.9.1(2)）。
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut r = Self::empty();
        let primary = KeyMod {
            primary: true,
            ..KeyMod::default()
        };
        let alt = KeyMod {
            alt: true,
            ..KeyMod::default()
        };
        let primary_shift = KeyMod {
            primary: true,
            shift: true,
            alt: false,
        };
        r.bind(EditorChord::new(primary, "x"), EditCommand::Cut);
        r.bind(EditorChord::new(primary, "c"), EditCommand::Copy);
        r.bind(EditorChord::new(primary, "v"), EditCommand::Paste);
        r.bind(EditorChord::new(primary, "a"), EditCommand::SelectAll);
        r.bind(EditorChord::new(primary, "l"), EditCommand::SelectLine);
        r.bind(
            EditorChord::new(primary_shift, "k"),
            EditCommand::DeleteLine,
        );
        r.bind(EditorChord::new(primary, "d"), EditCommand::DuplicateLine);
        r.bind(EditorChord::new(alt, "up"), EditCommand::MoveLineUp);
        r.bind(EditorChord::new(alt, "down"), EditCommand::MoveLineDown);
        r.bind(EditorChord::new(primary, "/"), EditCommand::ToggleComment);
        r.bind(EditorChord::new(primary, "]"), EditCommand::Indent);
        r.bind(EditorChord::new(primary, "["), EditCommand::Outdent);
        r.bind(EditorChord::new(primary, "f"), EditCommand::Find);
        r.bind(EditorChord::new(primary, "h"), EditCommand::Replace);
        r
    }

    /// 注册或覆盖快捷键绑定。
    pub fn bind(&mut self, chord: EditorChord, command: EditCommand) {
        self.bindings.insert(chord, command);
    }

    /// 根据快捷键查找对应命令。
    #[must_use]
    pub fn lookup(&self, chord: &EditorChord) -> Option<EditCommand> {
        self.bindings.get(chord).copied()
    }

    /// 解析快捷键并直接派发执行到 `editor`。
    ///
    /// # Errors
    /// 事务变更越界或 UTF-8 边界非法时返回 [`EditorError`]。
    pub fn dispatch(
        &self,
        chord: &EditorChord,
        editor: &mut EditorState,
        clipboard_text: Option<&str>,
    ) -> Result<DispatchOutcome, EditorError> {
        let Some(cmd) = self.lookup(chord) else {
            return Ok(DispatchOutcome::Unhandled);
        };
        execute_command(cmd, editor, clipboard_text)
    }
}

/// 直接执行单条 [`EditCommand`] 到 [`EditorState`]。
///
/// # Errors
/// 事务构建或应用失败时返回 [`EditorError`]。
pub fn execute_command(
    command: EditCommand,
    editor: &mut EditorState,
    clipboard_text: Option<&str>,
) -> Result<DispatchOutcome, EditorError> {
    let text = editor.doc().to_string_owned();
    let doc_len = text.len();
    let primary = editor.selection().primary();
    let head = primary.head().min(doc_len);
    let sel_start = primary.from().min(doc_len);
    let sel_end = primary.to().min(doc_len);

    match command {
        EditCommand::Find | EditCommand::Replace => Ok(DispatchOutcome::OpenPanel(command)),
        EditCommand::Copy => Ok(DispatchOutcome::ClipboardWrite(
            text[sel_start..sel_end].to_owned(),
        )),
        EditCommand::Cut => {
            let cut = text[sel_start..sel_end].to_owned();
            if sel_start < sel_end {
                let cs = ChangeSet::new(doc_len, vec![Change::new(sel_start, sel_end, "")?])?;
                let next_sel = Selection::single(SelectionRange::caret(sel_start));
                *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            }
            Ok(DispatchOutcome::ClipboardWrite(cut))
        }
        EditCommand::Paste => {
            let payload = clipboard_text.unwrap_or("");
            let cs = ChangeSet::new(
                doc_len,
                vec![Change::new(sel_start, sel_end, payload.to_owned())?],
            )?;
            let next_pos = sel_start + payload.len();
            let next_sel = Selection::single(SelectionRange::caret(next_pos));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::SelectAll => {
            let cs = ChangeSet::empty(doc_len);
            let next_sel = Selection::single(SelectionRange::new(0, doc_len));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::SelectLine => {
            let (ls, le) = line_byte_bounds(&text, head);
            let cs = ChangeSet::empty(doc_len);
            let next_sel = Selection::single(SelectionRange::new(ls, le));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::DeleteLine => {
            let (ls, le) = line_byte_bounds(&text, head);
            let delete_end = if le < doc_len && text.as_bytes()[le] == b'\n' {
                le + 1
            } else {
                le
            };
            let delete_start = if delete_end == doc_len && ls > 0 {
                ls - 1
            } else {
                ls
            };
            let cs = ChangeSet::new(doc_len, vec![Change::new(delete_start, delete_end, "")?])?;
            let next_sel = Selection::single(SelectionRange::caret(delete_start));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::DuplicateLine => {
            let (ls, le) = line_byte_bounds(&text, head);
            let line = &text[ls..le];
            let insert_text = format!("\n{line}");
            let cs = ChangeSet::new(doc_len, vec![Change::new(le, le, insert_text)?])?;
            let next_sel = Selection::single(SelectionRange::caret(le + 1 + line.len()));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::MoveLineUp => {
            let (ls, le) = line_byte_bounds(&text, head);
            if ls == 0 {
                return Ok(DispatchOutcome::Applied);
            }
            let (prev_s, prev_e) = line_byte_bounds(&text, ls - 1);
            let swapped = format!("{}\n{}", &text[ls..le], &text[prev_s..prev_e]);
            let cs = ChangeSet::new(doc_len, vec![Change::new(prev_s, le, swapped)?])?;
            let next_sel = Selection::single(SelectionRange::caret(prev_s));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::MoveLineDown => {
            let (ls, le) = line_byte_bounds(&text, head);
            if le >= doc_len {
                return Ok(DispatchOutcome::Applied);
            }
            let next_start = le + 1;
            let (next_s, next_e) = line_byte_bounds(&text, next_start);
            let swapped = format!("{}\n{}", &text[next_s..next_e], &text[ls..le]);
            let cs = ChangeSet::new(doc_len, vec![Change::new(ls, next_e, swapped)?])?;
            let next_caret = ls + (next_e - next_s) + 1;
            let next_sel = Selection::single(SelectionRange::caret(next_caret));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::ToggleComment => {
            let (ls, le) = line_byte_bounds(&text, head);
            let line = &text[ls..le];
            let trimmed_offset = line.len() - line.trim_start().len();
            let prefix_pos = ls + trimmed_offset;
            let cs = if text[prefix_pos..le].starts_with("// ") {
                ChangeSet::new(doc_len, vec![Change::new(prefix_pos, prefix_pos + 3, "")?])?
            } else if text[prefix_pos..le].starts_with("//") {
                ChangeSet::new(doc_len, vec![Change::new(prefix_pos, prefix_pos + 2, "")?])?
            } else {
                ChangeSet::new(doc_len, vec![Change::new(prefix_pos, prefix_pos, "// ")?])?
            };
            *editor = editor.apply(Transaction::new(cs))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::Indent => {
            let (ls, _) = line_byte_bounds(&text, head);
            let cs = ChangeSet::new(doc_len, vec![Change::new(ls, ls, "  ")?])?;
            let next_sel = Selection::single(SelectionRange::caret(head + 2));
            *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            Ok(DispatchOutcome::Applied)
        }
        EditCommand::Outdent => {
            let (ls, le) = line_byte_bounds(&text, head);
            let line = &text[ls..le];
            let remove = if line.starts_with("  ") {
                2
            } else if line.starts_with('\t') || line.starts_with(' ') {
                1
            } else {
                0
            };
            if remove > 0 {
                let cs = ChangeSet::new(doc_len, vec![Change::new(ls, ls + remove, "")?])?;
                let next_sel =
                    Selection::single(SelectionRange::caret(head.saturating_sub(remove)));
                *editor = editor.apply(Transaction::new(cs).with_selection(next_sel))?;
            }
            Ok(DispatchOutcome::Applied)
        }
    }
}

/// 返回包含 `offset` 的行的 `[line_start, line_end)`（不含末尾 `\n`）。
fn line_byte_bounds(text: &str, offset: usize) -> (usize, usize) {
    let clamped = offset.min(text.len());
    let start = text[..clamped].rfind('\n').map_or(0, |i| i + 1);
    let end = text[clamped..]
        .find('\n')
        .map_or(text.len(), |i| clamped + i);
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_editing_router_executes_line_ops_comment_indent_and_clipboard()
    -> Result<(), EditorError> {
        let router = EditingRouter::with_defaults();
        let mut ed = EditorState::new("alpha\nbeta\ngamma");
        let primary = KeyMod {
            primary: true,
            ..KeyMod::default()
        };
        let alt = KeyMod {
            alt: true,
            ..KeyMod::default()
        };

        // 光标在第 1 行（alpha）：下移一行 → beta / alpha / gamma。
        router.dispatch(&EditorChord::new(alt, "down"), &mut ed, None)?;
        assert_eq!(ed.doc().to_string_owned(), "beta\nalpha\ngamma");

        // 切换注释与缩进。
        router.dispatch(&EditorChord::new(primary, "/"), &mut ed, None)?;
        assert_eq!(ed.doc().to_string_owned(), "beta\n// alpha\ngamma");
        router.dispatch(&EditorChord::new(primary, "]"), &mut ed, None)?;
        assert_eq!(ed.doc().to_string_owned(), "beta\n  // alpha\ngamma");
        router.dispatch(&EditorChord::new(primary, "["), &mut ed, None)?;
        assert_eq!(ed.doc().to_string_owned(), "beta\n// alpha\ngamma");
        router.dispatch(&EditorChord::new(primary, "/"), &mut ed, None)?;
        assert_eq!(ed.doc().to_string_owned(), "beta\nalpha\ngamma");

        // 复制行与删除行。
        router.dispatch(&EditorChord::new(primary, "d"), &mut ed, None)?;
        assert_eq!(ed.doc().to_string_owned(), "beta\nalpha\nalpha\ngamma");
        router.dispatch(
            &EditorChord::new(
                KeyMod {
                    primary: true,
                    shift: true,
                    alt: false,
                },
                "k",
            ),
            &mut ed,
            None,
        )?;
        assert_eq!(ed.doc().to_string_owned(), "beta\nalpha\ngamma");

        // 全选 + 复制。
        router.dispatch(&EditorChord::new(primary, "a"), &mut ed, None)?;
        let out = router.dispatch(&EditorChord::new(primary, "c"), &mut ed, None)?;
        assert_eq!(
            out,
            DispatchOutcome::ClipboardWrite(String::from("beta\nalpha\ngamma"))
        );
        Ok(())
    }
}
