# P0-004 · SectionList 功能

ID: L1/SectionList/function

实现: `crates/apex-components/src/section_list.rs:12,51,75,156`（分组数据、受控折叠与选择、按组/局部行惰性生成视图）；`crates/apex-components/src/virtual_list.rs:104,469`、`crates/apex-components/src/paint.rs:250`（粘性组头只挂载一次，下一组顶推，折叠保持滚动锚点）；`crates/apex-components/src/virtual_tree.rs:264`、`crates/apex-runtime/src/accessibility.rs`（行导航与 AccessKit 动作）。规格：`CREMA-PARITY.md:323`（仅需求参照）。

复现: Apex 仓库，Rust 1.96.1：`cargo test --locked -j 2 -p apex-runtime -p apex-test --all-features --lib --test accessibility --test section_list section_list`。

结果: Windows 11 x86_64 原生，5 通过、0 失败；既有 runtime、虚拟列表/树/表/网格和 AccessKit 回归 51 通过；`cargo fmt --all --check` 和 `cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings` 通过。原始输出：`target/crema-parity/P0-004-{targeted,regression,clippy}-windows.log`。

| Apex 测试 | 验证 |
| --- | --- |
| `section_list_pins_one_heading_and_pushes_it_at_the_next_group` | 100,000 行组，滚动保持单一组头 ID 与命中，切换组顶推和关闭粘性，观测生成不足 80 行 |
| `section_list_collapses_at_the_scroll_anchor_and_selects_a_local_index` | 点按粘性组头折叠并保持锚点；组内选择事件与状态，隐藏仍保留选择；空组、未知组、越界输入 |
| `section_list_rejects_duplicates_overflow_and_invalid_heights` | 重复主键/尺寸溢出/无效行高报错；空源无行生成且不可滚动 |
| `section_list_keys_reveal_the_focused_row_and_leave_on_tab` | Up/Down/Home/End、Enter、Left/Right、长距离滚动恢复可见焦点，Tab/Shift+Tab 仅经过一次列表 |
| `section_list_accesskit_exposes_group_expansion_and_leaf_selection` | AccessKit List/Group/ListItem、展开状态与动作、选中状态 |

范围：视图使用固定行高；不足两行的视口不叠放粘性组头。只记录功能格，四主题黄金图与完整交互、键盘、a11y 维度单独验收。
