# P0-002 · SearchBox 功能

ID: L1/SearchBox/function

实现: `crates/apex-components/src/widgets/search.rs:38`（受控值、候选上限、查询版本、提交和清除），`:174`（独立搜索视图、状态提示）；`crates/apex-components/src/edit.rs` 与 `crates/apex-runtime/src/keyboard.rs`（复用 retained 文本编辑及 IME），`crates/apex-runtime/src/accessibility.rs`（AccessKit 搜索角色及名称）。

复现: Apex 仓库，Rust 1.96.1：`cargo test --locked -j 2 -p apex-runtime --lib --test accessibility --all-features search_box`；`cargo test --locked -j 2 -p apex-test --test search_box --all-features`。

结果: Windows 11 x86_64 原生，前一命令 2 通过、0 失败，后一命令 2 通过、0 失败；`cargo fmt --all --check` 与 `cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings` 通过。原始输出见 `target/crema-parity/P0-002-{runtime,harness,clippy}-windows.log`。

| Apex 测试 | 验证 |
| --- | --- |
| `search_box_model_rejects_aba_results_invalid_input_and_unbounded_lists` | 过滤空非法候选，最多八条，拒绝过期及 ABA 同值的候选和清除前的结果 |
| `search_box_renders_placeholder_and_selects_and_clears_via_pointer` | 软件渲染显示占位；指针选择、清除与事件；选中候选自动提交，受控值与事件一致，取消旧候选回调 |
| `search_box_keyboard_rejects_blank_and_repeat_and_keeps_focus_for_ime` | 空白不提交、Enter 去重、方向键候选、Escape 忽略未提交的 IME、输入焦点不移到候选 |
| `search_box_accessibility_names_cursor_and_result_state` | AccessKit 搜索角色、标签、占位、选中状态、结果播报及无候选状态 |

范围：仅功能格。未执行四主题黄金图、完整交互/键盘矩阵与原生辅助技术；不得据此勾选其他四维。
