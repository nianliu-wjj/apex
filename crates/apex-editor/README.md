# apex-editor

Apex 的文档编辑内核：持久化分块 COW `Rope`、可逆 `ChangeSet` 坐标映射、不可变 `EditorState`、超大文件分段读写，以及补全 / 缩进 / 搜索 / 符号 / 富文档 / LSP / Vim 状态模型。

## 模块作用

- **定位**：纯文档域组件，不持有窗口、渲染器或语言服务器进程。上游为 `apex-app`、`apex-components` 提供文本模型、选区、撤销历史、装饰区间与虚拟视口计算。
- **依赖**：`apex-virtual`（`SizeTable` 行高索引）、`unicode-segmentation`（字素边界）、`memchr`（块内换行计数）、`thiserror`（`EditorError`）；可选 `logging` feature 引入 `apex-log`。
- **边界**：只定义 LSP 接入契约（`LanguageClient`、`LspPipeline`）、语法注册表与键位模型，不实现具体语言服务器或绘制。

## 已实现功能

### 文本与坐标（`rope.rs`、`changeset.rs`）

- `Rope::from_str` 线性切分为约 4 KiB 的 `Arc<Chunk>` 并构建 `byte_prefix` / `line_prefix`；`replace` 写时复制，仅重建被覆盖块，合并结果超过 `CHUNK_MAX_BYTES = 8192` 时按 4 KiB 重切。
- `len_bytes`、`len_lines`（空文档为 1）、`is_char_boundary`、`byte_to_line`、`line_to_byte`、`line_text`、`slice_to_string`、`to_string_owned` 均做边界校验。
- 字素级导航 `adjacent_grapheme`、`floor_grapheme_boundary` 用 `GraphemeCursor` 跨块查询而不拍平全文；`char_count`、`byte_at_char` 在不复制区间的前提下换算。
- `Change::new`、`ChangeSet::new(old_len, changes)` 校验有序、无重叠、不越界；`apply` 从后向前应用以保持旧坐标有效；`map_pos(pos, MapAssoc::{Before, After})` 提供插入点偏置；`invert` 生成精确逆变更；`compose` 合并为单个包围替换。

### 编辑状态（`state.rs`、`decoration.rs`）

- `SelectionRange`（`anchor`/`head`/`from`/`to`/`is_empty`）与 `Selection::{single, multi, primary, ranges, map}`，多选区按 `from()` 排序并钳制主索引。
- `EditorState`：`new`、`doc`、`selection`、`decorations`、`ime`、`revision`、`with_selection`、`with_decorations`、`apply(Transaction)`、`undo`、`redo`、`insert_at_cursors`、`set_ime_preedit`、`commit_ime`；历史栈上限 `MAX_HISTORY_STEPS = 256`，新事务清空 redo。
- `Transaction::{new, with_selection, record_history}`；`ImeComposition` 预编辑层不写入文档、不进入撤销历史。
- `DecorationKind::{Syntax, DiagnosticError, DiagnosticWarning, SearchMatch, Annotation}`；`DecorationSet::{from_items, items, query_range, map}`，宽度塌缩为 0 的区间在映射时丢弃。
- `EditorViewport::{new, measure_line, set_scroll_y, scroll_y, visible_lines, top_gap}` 复用 `SizeTable`，行高变化后按领先行锚点恢复滚动位置。

### 文件与语言特性（`features.rs`、`large_and_views.rs`、`large_text_edit.rs`）

- 行尾：`detect_line_ending`、`normalize_to_lf`、`restore_line_ending`；搜索：`find_all`、`replace_all_changeset`（单次可撤销批量替换）。
- `highlight_rust` 词法识别关键字、字符串（含转义）、行/块注释与数字，输出 `DecorationSet`。
- LSP 契约：`LanguageClient`（`diagnostics`、`hover`）、`LspDiagnostic`、`LspHover`、`DiagnosticSeverity`、`diagnostics_to_decorations`。
- `decode_with_format` / `encode_with_format` 保留 BOM、CRLF 与结尾换行元数据（`FileFormatMeta`）；非法 UTF-8 走 `from_utf8_lossy` 替换。
- `ProgressiveLargeText` 按 64 KiB 块增量建索引（`advance_index`、`read_lines`），总行数未知时也能先返回首屏；`LargeText::open` / `read_line` 走全量索引；`LARGE_FILE_THRESHOLD_BYTES = 16 MiB` 只是宿主选型建议。
- `LargeTextEdit`：文件 + 内存片段的 piece table，`open` 不读源文件，`read_at` / `read_utf8_at` 按字节窗口读取，`replace` 校验 UTF-8 续字节，`write_to` 流式导出且从不改写源文件。
- `SharedDoc`（`attach_view`、`insert_from_view`、`view_cursor`）、`FoldRange` / `FoldState`、`MinimapProjection::sample`、`multi_selection_paste`、`MultiFileCasTransaction`（预检 + 语法闸门 + 逆序回滚）。

### 编辑器产品态与 Vim（`pro_v3.rs`、`rich_doc.rs`、`syntax_lsp_vim.rs`）

- `CompletionList::{new, filter, visible_items, select_next, select_prev, selected_item}`、`CompletionItem`、`CompletionKind`。
- `IndentEngine::{spaces, tabs, auto_indent_after_newline, auto_close_pair, find_matching_bracket}`；`SearchReplaceState`；`SymbolIndex::{scan, search}`；`RichHtmlCodec::{paragraphs_to_html, html_to_paragraphs}`；`EditorKeymapPreset::{Vim, Emacs, Sublime}`。
- `RichSchema` / `NodeSpec` / `RichNode::create_checked` 结构校验；`RichStep::{to_json, from_json, step_map, invert}`；`rebase_steps`；`RichDecoration::map`。
- `SyntaxRegistry::{with_builtins, with_extended_builtins, register, language_count, highlight_budgeted}`：纯数据 `LanguageDef`，内置 17 种语言；`highlight_budgeted` 返回 `start_line` 起至多 `line_budget` 行的逐行 `SyntaxToken` 与“是否已到末尾”。
- `LspPipeline`：`send_request`、`cancel_request`、`complete_response`（修订号落后即丢弃）、`publish_diagnostics`、`take_ready_responses`；`utf8_to_lsp_utf16` / `lsp_utf16_to_utf8`。
- `VimEngine`：`VimMode` 四态、数字前缀、`dd` 计数、宏录制回放，命令以 `"move_down:3"` 字符串经 `take_commands` 交给宿主；`BidiCaretPos` / `BidiSticky` 描述双向文本双光标。

## 实现原理

`Rope` 编辑只复制受影响块，其余块 `Arc::clone` 共享，因此快照成本是 O(块数) 而非 O(字节数)：

```mermaid
flowchart LR
    subgraph OLD["旧 Rope"]
        A0["Chunk0"] --- A1["Chunk1"] --- A2["Chunk2"]
    end
    subgraph NEW["replace(5000..6000) 后"]
        B0["Chunk0（共享）"] --- B1["重建块 1"] --- B2["Chunk2（共享）"]
    end
    OLD -->|"仅克隆未受影响块的 Arc"| NEW
```

`EditorState` 的每个事务都走同一条不可变路径，任何失败都不会留下半更新状态：

```rust
// crates/apex-editor/src/state.rs
let next_doc = tx.changes.apply(&self.doc)?;
let next_selection = tx.selection.unwrap_or_else(|| self.selection.map(&tx.changes));
let next_decorations = self.decorations.map(&tx.changes);

if tx.record_history && !tx.changes.is_empty() {
    let inverse = tx.changes.invert(&self.doc)?;
    undo_stack.push(HistoryEntry { inverse, selection_before: self.selection.clone() });
    if undo_stack.len() > MAX_HISTORY_STEPS { undo_stack.remove(0); }
    redo_stack.clear();
}
```

坐标偏置决定插入点行为：光标用 `After` 随插入右移，装饰右端用 `Before` 停在插入点：

```rust
// crates/apex-editor/src/changeset.rs
} else if change.start == change.end {
    if assoc == MapAssoc::After { delta += added; }
    break;
} else {
    let mapped_start = (change.start as isize + delta).max(0) as usize;
    return match assoc {
        MapAssoc::Before => mapped_start,
        MapAssoc::After => mapped_start + change.insert.len(),
    };
}
```

大文件按“是否需要总行数 / 是否需要编辑”分三条路径：

```mermaid
flowchart TD
    F["源文件"] --> Q{"宿主需要什么"}
    Q -->|"≤16 MiB 且频繁随机编辑"| R["Rope 全量装载"]
    Q -->|"只读、要首屏快"| P["ProgressiveLargeText：64 KiB 块按需索引"]
    Q -->|"只读、任意行随机访问"| L["LargeText：一次扫全量行索引"]
    Q -->|"只读 + 局部替换"| E["LargeTextEdit：文件 + 插入片段"]
```

## 使用方式

```rust
use apex_editor::{Change, ChangeSet, EditorState, MapAssoc, Selection, SelectionRange};

fn main() -> Result<(), apex_editor::EditorError> {
    let state = EditorState::new("hello world")
        .with_selection(Selection::single(SelectionRange::caret(5)));
    let next = state.insert_at_cursors(", Apex")?;
    assert_eq!(next.doc().to_string_owned(), "hello, Apex world");

    // 撤销基于事务中保存的逆 ChangeSet
    let undone = next.undo()?.expect("undo step");
    assert_eq!(undone.doc().to_string_owned(), "hello world");
    assert!(undone.redo()?.is_some());

    // 坐标映射：插入点之后的位置整体右移 6 字节
    let cs = ChangeSet::new(11, vec![Change::new(5, 5, ", Apex")?])?;
    assert_eq!(cs.map_pos(0, MapAssoc::After), 0);
    assert_eq!(cs.map_pos(7, MapAssoc::After), 13);
    Ok(())
}
```

## 测试与校验

```sh
cargo test -p apex-editor --all-targets
cargo clippy -p apex-editor --all-targets -- -D warnings
```

`tests/rope_cases.rs`、`tests/changeset_cases.rs`、`tests/state_cases.rs`、`tests/large_text_edit.rs`、`tests/v3_editor_pro.rs` 等覆盖各层；`examples/large_text_probe.rs` 可实测百万行装载与局部编辑。

## 已知边界

- `ChangeSet::compose` 压缩为包围替换，结果正确但不是最小变更集。
- `find_all` 大小写不敏感模式只折叠 ASCII，无正则/全词匹配。
- `highlight_rust` 未处理字符字面量、raw string 与生命周期标记。
- `VimEngine` 只维护模式与固定命令词表，Insert 模式不产生插入命令。
- `highlight_budgeted` 只限制输出行数，块注释状态仍从第 0 行重建。
- `LargeTextEdit` 假定源文件不变；`locate` 按 piece 数线性扫描，长编辑链下应改用加权索引。
