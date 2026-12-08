# P0-008 · AgendaView · 功能

ID: L1/AgendaView/function

实现: `crates/apex-components/src/widgets/agenda.rs:15`（`widgets::{AgendaEntry, AgendaEvent, AgendaView}`）、`:42`（按民用日期归组的响应式模型与独立选中日期）、`:81`（虚拟日期/条目视图、空态、选择/新增），`crates/apex-components/src/section_list.rs:57`（共享窗口化行），`crates/apex-components/src/virtual_tree.rs:270`（组内导航），`crates/apex-runtime/src/accessibility.rs:225`（日期标题及级别）。

Windows 11 x86_64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-test -p apex-runtime --all-features --lib --test agenda --test accessibility --test section_list --no-fail-fast agenda_
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --all-features --lib --test agenda --test accessibility --test section_list --test code_editor --no-fail-fast
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。日志 `target/crema-parity/P0-008-{targeted,regression,clippy}-windows.log`。

结果: 4 项定向测试通过；相关包回归 85 项通过、0 失败；格式和全工作区 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `agenda_groups_unsorted_entries_by_civil_date_and_routes_pointer_selection` | 闰日与跨日排序、同日输入顺序、点击日期或条目选中其所在日、选中色与新增回调。 |
| `agenda_empty_view_retains_external_selection_and_disabled_add` | 无条目时静态状态、未选中时禁用新增、外部选择无条目的一天及替换/清空数据不误发用户事件。 |
| `agenda_host_keys_reveal_dates_entries_and_leave_on_tab` | 在数百条记录的列表中测试 Home、End、方向键滚动揭示条目，Enter 选择，Tab 离开列表进入新增按钮。 |
| `agenda_accesskit_exposes_selected_days_and_add_actions` | AccessKit 列表、一级日期标题、条目、选中变化与新增按钮的禁用/激活。 |

只验收功能格。未用本回执替代四主题黄金图、逐维交互/键盘/a11y 矩阵或真实读屏验收。
