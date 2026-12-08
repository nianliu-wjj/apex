# P0-012 · TreeView · 功能

ID: L1/TreeView/function

实现: `crates/apex-components/src/tree_view.rs:33,64,96,123,171`（`TreeView` 公开模型、稳定键刷新、单选/多选、可取消请求与相对深度的异步子树、命名视图）；`crates/apex-components/src/virtual_tree.rs:185`（复用虚拟化投影）；`crates/apex-components/src/pointer.rs:231`、`crates/apex-runtime/src/keyboard.rs:228`、`crates/apex-runtime/src/accessibility.rs:296`（输入和语义桥）。

已读：`CREMA-PARITY.md:113,207,334,552,703`、共享 CSV 的 `TreeView` 行和只读 `parity/element-plus.md:145`。Apex 读取 `virtual_tree.rs`、`section_list.rs`、`virtual_list.rs`、`tree.rs`、`pointer.rs`、`focus.rs`、运行时键盘和 AccessKit，以及旧树和分组列表测试。旧 `VirtualTree` 保留零基语义深度和既有按键/点按行为。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，在 Apex 根目录：

```powershell
cargo fmt --all --check
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --lib --test accessibility --test virtual_tree --test tree_view --test section_list --all-features --no-fail-fast
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上三条，日志 `target/crema-parity/P0-012-{targeted,clippy}-windows.log`。

结果: 97 项通过、0 失败；格式与严格 Clippy 通过。包括 VirtualTree 10 万行挂载上界和原有 SectionList 回归。

| 新测试 | 可复核行为 |
| --- | --- |
| `tree_view_pointer_multiselect_survives_collapse_and_keyed_reorder` | Harness 实际点按折叠/选择；子项折叠保留选择；重排保留行身份和状态；删除清理选择。 |
| `tree_view_deferred_children_reject_stale_and_invalid_responses` | ManualClock 前进期间无子行；取消和更新后的请求不能回写；拒绝重复键和错误深度且活跃请求可纠正；并发请求隔离、失败重试、空成功转叶及单选互斥。 |
| `tree_view_keyboard_navigates_pending_and_selected_rows_independently` | Tab / Shift+Tab 进出单停靠点；方向、Home/End 可见焦点；加载中向右不误跳；Space 多选忽略重复键；Enter 激活独立于折叠。 |
| `tree_view_accesskit_exposes_multi_selection_loading_and_actions` | 命名 Tree / TreeItem、多选、深度、选中、展开和忙状态，真实 AccessKit Expand / Focus / Click 分发。 |

只回写功能格。异步工作由调用者调度，UI 不自行创建线程；完成消息回到所属 UI 图。重设源或并入子树使用既有整体源校验；没有宣称超大树选中操作、原生屏幕阅读器或四主题视觉已验收。
