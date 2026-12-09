# P0-026 · chart-4

ID: L2/token/chart-4

实现: `crates/apex-components/src/theme.rs:195,495,555,616` 的 `ColorToken::Chart4` 调色板在原序号后追加；`crates/apex-components/src/theme_editor.rs:229` 检查实际绘图表面，两处 CSS 导出提供 `--apex-color-chart-4`。`crates/apex-app/examples/ops_console.rs:39,77,152` 的 Ops Console 内存图用该色绘制独立六柱序列，软件 UI 和 SVG 复用同一向量场景。已有帧耗时和 CPU 图保持原有配色。

已读：Token CSV `chart-4`、附录 B §6.3、`parity/shadcn-ui.md:25`；Apex `Theme` / `ThemeDocument` / CSS 导出、主题测试、Ops Console、`widgets::flow` 与离屏绘图。现况：原先只有 RSS 文本，没有可消费第四序列配色的内存图。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC；Apex 根目录；离屏软件 720×480 @ 1.0。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 --workspace --all-features --test theme_tokens --example ops_console -- --nocapture
cargo fmt --all --check
cargo clippy --locked -j 1 --workspace --all-targets --all-features -- -D warnings
```

结果: 9 个测试通过（主题 6，Ops Console 3），0 失败；格式及工作区严格 Clippy 通过。`chart_4_meets_contrast_on_plot_surfaces_in_all_three_modes` 检查两处 CSS 导出、JSON 自定义覆盖回读及不足对比度告警。`memory_chart_uses_chart_4_for_svg_and_software_bars_in_each_mode` 逐模式及单独覆盖色核对同一遥测面板中的内存图可见边界、背景、六柱中心软件像素、六个 SVG path 的填色，并区分 Chart2/Chart3。日志 `target/crema-parity/P0-026-{theme-ops,clippy}-windows.log`。

| 模式 | Chart4 | Canvas/Surface/Layer/Overlay 最小对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#9a4900` | 5.5515:1 | 4.5:1 |
| Dark | `#f5b879` | 6.8528:1 | 4.5:1 |
| High contrast | `#ffd18d` | 12.6383:1 | 7:1 |

仅验收 Chart4；RSS 序列是演示样本，不是系统性能采样；未更新黄金图。
