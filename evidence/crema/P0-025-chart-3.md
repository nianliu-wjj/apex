# P0-025 · chart-3

ID: L2/token/chart-3

实现: `crates/apex-components/src/theme.rs:193,490,549,609` 追加 `ColorToken::Chart3`，保留现有 token 序号；`theme_editor.rs:229` 纳入四种绘图背景的对比度审计，并使用 `--apex-color-chart-3` 导出。`crates/apex-app/examples/ops_console.rs:27,65` 在帧耗时图旁为独立的 CPU 负载样本绘制六柱图；软件画面和 SVG 都用该序列填色，帧耗时仍使用 Chart2，两个图有可读标题和语义名。

已读：Token CSV `chart-3`、Crema `CREMA-PARITY.md:350,356,607,705`、`parity/shadcn-ui.md:25`；Apex 主题、主题编辑器、现有遥测柱、`CanvasScene` 及 `UiTree` 查找/边界。现况差异：原先终端只有一项 CPU 状态文本，无独立序列颜色或 CPU 柱图。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC；Apex 根目录；离屏软件 720×360 @ 1.0。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 --workspace --all-features --test theme_tokens --example ops_console -- --nocapture
cargo fmt --all --check
cargo clippy --locked -j 1 --workspace --all-targets --all-features -- -D warnings
```

结果: 7 个测试通过，0 失败；格式与工作区严格 Clippy 通过。`chart_3_meets_contrast_on_plot_surfaces_in_all_three_modes` 核验两处 CSS 导出、覆盖色 JSON 回读及对比度告警；`cpu_chart_uses_chart_3_for_svg_and_software_bars_in_each_mode` 在三个内置模式和只覆盖 Chart3 的配色中验证实际并排 UI 的 CPU 图边界、背景、六柱中心像素及六个 SVG path 的填色。同一命令中的 Chart2 用例仍通过。日志 `target/crema-parity/P0-025-{theme-ops,clippy}-windows.log`。

| 模式 | Chart3 | Canvas/Surface/Layer/Overlay 最小对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#6333a1` | 7.3331:1 | 4.5:1 |
| Dark | `#d1a4e8` | 5.8100:1 | 4.5:1 |
| High contrast | `#e0b8ff` | 10.6795:1 | 7:1 |

仅验收 Chart3；样本是演示数据，不是系统性能采样；无黄金图更新。
