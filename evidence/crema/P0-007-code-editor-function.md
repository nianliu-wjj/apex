# P0-007 · CodeEditor · 功能

ID: L1/CodeEditor/function

实现: `crates/apex-components/src/widgets/code_editor.rs:25`（`widgets::CodeEditor`、持久文档、只读、撤销/重做及行列/选区状态）、`crates/apex-components/src/virtual_list.rs:297`（窗口化行）、`crates/apex-components/src/paint.rs:768`（正文、行号、选区、光标与 IME 预编辑）、`crates/apex-editor/src/rope.rs:135`（跨块字素游标）、`crates/apex-runtime/src/accessibility.rs:374`（多行文本输入角色、名称、值及选择）。

Windows 11 x86_64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-editor --test rope_cases unicode_clusters_cross_rope_chunk_boundaries
cargo test --locked -j 2 -p apex-test -p apex-runtime --all-features --lib --test code_editor --test accessibility --no-fail-fast code_editor
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。日志 `target/crema-parity/P0-007-{rope,targeted,clippy}-windows.log`。

结果: 6 项定向测试通过，0 失败；格式与全工作区 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `unicode_clusters_cross_rope_chunk_boundaries` | 组合字符、ZWJ 表情、区域指示符跨 Rope 块时游标仍按字素移动。 |
| `code_editor_empty_document_renders_gutter_caret_and_edits_graphemes` | Headless 软件渲染空文档的行号和聚焦光标；可插入换行，可一次退格删除复合表情。 |
| `code_editor_crlf_selection_and_ime_commit_are_atomic` | 软件渲染预编辑；取消不修改文档，提交可一次撤销并恢复原选区，重做保留 CRLF。 |
| `code_editor_host_keys_indent_navigate_and_respect_read_only` | 宿主派发方向键、Home/End、PageUp/PageDown、Tab/Shift+Tab 和修改键撤销/重做；只读保留导航和选择，不接受编辑。 |
| `code_editor_long_line_reveal_scroll_drag_and_theme_are_bounded` | 64 KiB 长行跟随光标横向揭示；20,002 行仅挂载 ≤14 行；轮滚、拖选、复制、候选窗矩形和主题重建状态均受检。 |
| `code_editor_accesskit_selection_uses_committed_multiline_runs` | AccessKit 树及多行 UTF-8 选区可复核；预编辑不是已提交正文，只读不接受替换。 |

只回写功能格；其余四维尚未逐维验收。该编辑器接收内存文本，未验证磁盘映射、3.9 GB/4100 万行打开到可编辑或 Winc 性能门禁。

2026-12-09 架构回归复验：`target/crema-parity/P0-010-workspace-windows.log` 中 `workspace_crates_have_zero_external_pub_struct_fields` 拦截 `CodeEditorStatus` 的四个外置 `pub` 字段；已按现有 `Getter` 约定改为 `line()`、`column()`、`anchor()`、`head()`（只读），迁移 AccessKit 和测试调用方。`cargo test --locked -j 2 -p apex-macros --test workspace_no_pub_fields --all-features` 通过（1/1，`target/crema-parity/P0-007-architecture-windows.log`），上表 5 个编辑器 UI 行为也在 `target/crema-parity/P0-011-regression-windows.log` 中复验通过。
