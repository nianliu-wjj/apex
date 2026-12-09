# P0-040 · Element Plus Light 配置阶段（◐）

当前游标：`L2/theme/elementPlusLight`。范围核对：附录 B §3.2 / §6.3、Crema `parity/element-plus.md` 和只读主题规格 `behavior/.../theme/Theme.java:358–451`；Apex `theme.rs`、`config.rs`、`state_matrix.rs`、按钮 recipe 和保留树的输入/焦点测试。Crema 只用于比对设计，不作为 Apex 证据。

- Apex 实现：`crates/apex-components/src/theme.rs::Theme::ELEMENT_PLUS_LIGHT` 是完整 `Theme`，共享 Light 的中性色、图表和状态色，配置独立的画布、正文、操作/选中态、侧栏、描边和文字尺寸/圆角。`ConfigOverrides::theme_preset` 一起应用颜色与设计度量，不覆盖 locale/density。
- 差异：基线强调蓝 `#409eff` 在浅色表面作为链接前景不能达到 4.5:1。Apex 的 `Action` 同时用作链接墨色与操作底色，使用 `#176bb4`、悬停 `#145b9a`、按下 `#104d84`，保留典型浅蓝选区而不降低对比度门槛。`element_plus_light_profile_resolves_accessible_tokens_and_metrics` 验证具体颜色、度量及语义配对；`normal_text_and_control_states_meet_aa_in_standard_presets` 检查四个文本表面与六种按钮变体的八种状态配对。
- `switching_presets_repaints_buttons_and_retains_focused_input` 通过真实挂载和重建带 key 的视图，检查 `Light → Dark → Contrast → ElementPlusLight` 的节点身份、已提交文本、选区、焦点、按钮填充/圆角和字形。夹具 400×144、比例 1.0、关闭系统字体，绑定 `font-test-data::CANTARELL_VF_TRIMMED` 到 `sans-serif`。这里是 retained paint 断言，不是 PNG 考核。矩阵 560 格也是结构检查。

Windows x86_64 / Rust 1.96.1：`cargo test --locked -p apex-components --all-features --test theme_presets --test theme_tokens --test v6_theme_editor_and_state_matrix`：2 + 7 + 2 通过；`cargo clippy --locked -p apex-components --all-targets --all-features -- -D warnings` 通过。原始输出分别在 `target/crema-parity/P0-040-profile-tests.log` 和 `P0-040-profile-clippy.log`。

本游标不计 ✅：共享验收仍需 Naive UI Light、四主题逐组件软件 PNG 及适用状态、人审基线、同指纹 `diffRatio ≤ 0.005` 复跑。未修改四张 CSV 或已跟踪的工作台黄金图。

## Naive UI Light 与五预设切换复测（◐）

- 本批当前游标仍是 `L2/theme/elementPlusLight`；Naive 配色是共享四主题验收的前置工作，不另计完成。设计参照：Crema `parity/naive-ui.md` 与 `Theme.java`；Apex 的 `Theme::NAIVE_UI_LIGHT` 给全 token 表提供解析值，独立设置画布、操作及选中态、侧栏与设计度量（字号 12/14/16，圆角 2/3/6）。为让链接和白字操作按钮达到 AA，强调绿从参考 `#18a058` 调整为 `#087a44`，hover/pressed 为 `#086b3c` / `#06572f`。
- `naive_ui_light_profile_resolves_accessible_tokens_and_metrics` 断言具体颜色、设计度量及语义对比度；同一组件树的 `switching_presets_repaints_buttons_and_retains_focused_input` 现在完整执行 `Light → Dark → Contrast → ElementPlusLight → NaiveUiLight`，核对输入内容、选区、焦点、真实按钮的填充、圆角与字形。700 格仍只是结构校验。
- Windows x86_64 / Rust 1.96.1：同一条 scoped `cargo test` 复跑 **3 + 7 + 2 通过**（`target/crema-parity/P0-040-naive-profile-tests.log`）；组件 crate 严格 Clippy 及全仓格式检查通过。没有新增经人工审查的四主题组件 PNG，两个主题的实际覆盖状态保持 ◐。

## 五预设结构矩阵回归（Windows，2026-12-09）

- `apex_components_state_matrix_audit!` 随公开的 `WidgetStateKind::ALL` 和 `ThemePreset::ALL` 校验每个组件的格数，不再将旧三预设的 21 格当成常量。`core_twenty_widgets_state_matrix_structural_audit` 与组件矩阵/主题编辑器测试通过（`cargo test --locked --workspace --all-features --test v6_state_matrix_macro --test v6_theme_editor_and_state_matrix`，1 + 2）。20 × 7 × 5 = 700 仍是结构检查，不是主题像素证据。
- `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`、`cargo test --locked --workspace --all-targets --all-features --no-fail-fast`、`cargo test --locked --workspace --doc --all-features` 均退出 0（`target/crema-parity/P0-040-structural-status.json`；原始日志同前缀）。常规测试记录 797 通过、7 忽略；文档测试 24 通过。
- 显式 `APEX_WORKBENCH_GOLDEN=check` 是独立门禁：旧 `0-dark-expanded.png` 有 14,227 / 799,200 像素超出逐通道 ±3 容差（最大通道差 5，首处 `(350, 22)`）。原始失败见 `target/crema-parity/P0-040-final-workbench-golden.log`。未运行 `update`；Button 和 IconButton 候选仍待人工审查，不计视觉或主题 ✅。
