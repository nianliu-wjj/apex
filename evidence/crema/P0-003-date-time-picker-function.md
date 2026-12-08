# P0-003 · DateTimePicker 功能

ID: L1/DateTimePicker/function

实现: `crates/apex-components/src/widgets/date_time.rs:30`（日期和 24 小时制值）、`:138`（提交值、草稿、步进与 UTC 偏移）、`:269`（日期下拉、时间编辑与应用/取消视图）；`crates/apex-components/src/edit.rs`、`crates/apex-runtime/src/keyboard.rs`（文本编辑和步进命令）、`crates/apex-runtime/src/accessibility.rs`（SpinButton 与名称、格式说明、值和步进动作）。规格：`CREMA-PARITY.md:321`（仅作需求参照）。

复现: Apex 仓库，Rust 1.96.1：`cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --lib --test accessibility --test date_time_picker --all-features date_time_picker`。

结果: Windows 11 x86_64 原生，4 通过、0 失败；`cargo fmt --all --check` 和 `cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings` 通过。原始输出：`target/crema-parity/P0-003-{targeted,clippy}-windows.log`。

| Apex 测试 | 验证 |
| --- | --- |
| `date_time_picker_validates_clock_format_offsets_and_civil_boundaries` | 12 点 AM/PM、非法日期时间、固定 UTC 偏移、步进跨日/闰月及日期范围边界 |
| `date_time_picker_keyboard_edits_commits_and_cancels_without_losing_focus` | Up/Down、Home/End、Enter/Escape；IME 先取消；焦点留在字段；无效输入不写入提交值 |
| `date_time_picker_accesskit_projects_name_timezone_value_and_step` | AccessKit SpinButton、名称、时区/格式、时钟值及有草稿语义的步进操作 |
| `date_time_picker_selects_calendar_date_and_rejects_invalid_draft_in_view` | 软件场景输入注入选择日历日期、应用、非法草稿错误和取消；受控值与提交事件 |

范围：规格中的时区采用明确的固定 UTC 偏移（±14 小时），不解析 IANA 地区名称或夏令时。仅功能格；未运行四主题黄金图和完整交互、键盘、a11y 矩阵，不勾选其他维度。
