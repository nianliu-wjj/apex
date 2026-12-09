# P0-024 · chart-2

ID: L2/token/chart-2

实现: `crates/apex-components/src/theme.rs:191,485,543,602` 追加语义 `ColorToken::Chart2`，保持既有 token 序号；`theme_editor.rs:229` 审核 Chart2 对 Canvas/Surface/Layer/Overlay 的对比度。`crates/apex-app/examples/ops_console.rs:18,27,115` 用 Chart2 生成 `apex_canvas::bar_chart`，窗口以同一组路径边界和填色绘制六根柱，SVG 也从该场景导出。ThemeDocument 和 TokenSet 都导出 `--apex-color-chart-2`。共享 CSV 的 `maps_to` 不写入。

已读：Token CSV `chart-2`、`D:/Crema/docs/crema/CREMA-PARITY.md:350,607,705`、`parity/shadcn-ui.md:25,29`，及 Apex 的 `theme.rs`、`theme_editor.rs`、`tokens.rs`、`ops_console.rs`、`apex-canvas/{charts,scene,path,svg}.rs`。现况差异：原示例固定蓝色，窗口仅显示柱数而不绘制图表。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，Apex 根目录；软件离屏 320×120，设备比例 1.0。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
$env:APEX_WORKBENCH_GOLDEN='check'
cargo test --locked -j 1 --workspace --all-features --test theme_tokens --test v6_theme_editor_and_state_matrix --test theme --test ui_modules --test workbench_visual -- --nocapture
cargo test --locked -j 1 -p apex-app --example ops_console --all-features
cargo run --locked -j 1 -p apex-app --example ops_console --all-features -- --headless
cargo fmt --all --check
cargo clippy --locked -j 1 -p apex-app -p apex-components -p apex-runtime -p apex-workbench --all-targets --all-features -- -D warnings
```

结果: 18 个测试通过，0 失败；示例离屏运行、格式和严格 Clippy 通过。`chart_2_meets_contrast_on_plot_surfaces_in_all_three_modes` 逐模式对比四种背景，核验两个 CSS 导出、覆盖值 JSON 回读及审计告警。`frame_chart_uses_chart_2_for_svg_and_software_bars_in_each_mode` 对三个内置模式加一个自定义覆盖，分别检查 SVG 的六个 path 填色、软件帧的六个柱心像素及绘图背景。现有工作台 12 张黄金图通过检查，未更新。日志：`target/crema-parity/P0-024-{theme,ops-example,ops-headless,clippy}-windows.log`。

| 模式 | Chart2 | 四个绘图背景最小对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#315abc` | 5.5646:1 | 4.5:1 |
| Dark | `#98b6ff` | 5.9718:1 | 4.5:1 |
| High contrast | `#a8c5ff` | 10.3590:1 | 7:1 |

本批仅验收 `chart-2`；用的是示例数据，不计组件四主题视觉、GPU 平台实测或性能门禁。
