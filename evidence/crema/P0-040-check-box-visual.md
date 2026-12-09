# P0-040 · CheckBox 软件像素候选（◐）

当前游标仍为 `L2/theme/elementPlusLight`。已读：组件台账 `CheckBox` 行、附录 B §3.2 / §6.3、`crates/apex-components/src/widgets/inputs.rs::checkbox_view`、`widgets/mod.rs` 按钮配方及 `tests/component_visual.rs`。在同一个主题验收项下复用已有软件图像夹具，挂载实际 CheckBox，没有复制 Crema 图片或写正式基线。

- [四主题候选图册](visual/P0-040/CheckBox-review.png) · [32 张原图 SHA-256](visual/P0-040/CheckBox-candidates.sha256) · [环境指纹](visual/P0-040/fingerprint.txt)。Windows 10.0.26300.7760 / x86-64、96 DPI、软件后端、固定 Segoe UI（`segoeui.ttf` SHA-256 `8134dbcd09e7b123c9a7f229d49cffbcb01352cc72ea5e1076b65d0dca9f73cd`）、无系统字体回退。
- 实际像素含默认、悬停、指针按下、Tab 焦点、禁用、已选、中间态、已选且禁用。`CheckboxModel` 没有独立的 loading/error 视图状态；不据此申请豁免。检查鼠标命中、Tab 环、八态 PNG 互异、分主题配色、字形与重复渲染均无变化。采样侧边填充，避免紧凑字形碰到顶部采样点。
- 32 张尺寸均为 144×64。原图在 `target/component-golden-candidates/checkbox-88048-1796785008/<fingerprint>/<theme>/CheckBox/<state>.png`；`apex-test::compare_golden` 以精确 RGB、无掩码比较两次独立软件绘制，每张 **0 / 9,216** 不同像素。正式门槛 `diffRatio ≤ 0.005`；没有人审基线，不计通过。

```powershell
cargo test --locked --workspace --all-features --test component_visual
$env:APEX_COMPONENT_GOLDEN_FONT = Join-Path $env:WINDIR Fonts/segoeui.ttf
$env:APEX_COMPONENT_GOLDEN = 'candidate'
cargo test --locked --workspace --all-features --test component_visual check_box_four_themes_eight_states -- --exact --nocapture
$env:APEX_COMPONENT_GOLDEN = 'check'
cargo test --locked --workspace --all-features --test component_visual check_box_four_themes_eight_states -- --exact --nocapture
Remove-Item Env:APEX_COMPONENT_GOLDEN, Env:APEX_COMPONENT_GOLDEN_FONT
```

Windows / Rust 1.96.1：smoke 4/4、候选 1/1 通过；`check` 在无经审查指纹目录时明确退出 101。原始日志 `target/crema-parity/P0-040-checkbox-{smoke-retry,candidate,reviewed-check}.log`。将环境清除后重新运行全仓格式、严格 Clippy、all-targets/all-features 测试与全特性 doctest，分别退出 0；全仓 **798 通过 / 7 忽略**，文档 **24 通过**。日志及退出码同目录 `P0-040-checkbox-{fmt,clippy,workspace,doc}.{log,exit}`。未改台账、未推进游标。
