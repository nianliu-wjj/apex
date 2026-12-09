# P0-027 · chart-5

ID: L2/token/chart-5

实现: 在 `crates/apex-components/src/theme.rs:197,500,561,623` 追加 `ColorToken::Chart5` 的三模式颜色，保持前四种图表色及已有 token 序号；`crates/apex-components/src/theme_editor.rs:229` 对实际绘图背景检查对比度，两种 CSS 导出口暴露 `--apex-color-chart-5`。`crates/apex-app/examples/ops_console.rs:48,97` 用该 token 绘制活动期 GPU 提交数演示图，实际 UI 和 SVG 共享条形向量场景。

已读：Token CSV `chart-5`、附录 B §6.3、`parity/shadcn-ui.md:25`；Apex `Theme` / `ThemeDocument`、Ops Console、apex-canvas 条形序列及 SVG、现有主题/软件像素测试。原先终端只有空闲期 GPU 提交数状态，无第五序列的消费路径。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC；Apex 根目录；Ops Console 离屏软件 720×480 @ 1.0。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
$env:APEX_WORKBENCH_GOLDEN='check'
cargo test --locked -j 1 --workspace --all-features --test theme_tokens --example ops_console --test workbench_visual -- --nocapture
cargo fmt --all --check
cargo clippy --locked -j 1 --workspace --all-features --test theme_tokens --example ops_console --test workbench_visual -- -D warnings
```

结果: 12 个测试通过（主题 7、Ops Console 4、工作台黄金图回归 1），0 失败；格式和涉及目标的严格 Clippy 通过。`chart_5_meets_contrast_on_plot_surfaces_in_all_three_modes` 覆盖两种 CSS 导出、JSON 自定义覆盖及对比度告警；`submits_chart_uses_chart_5_for_svg_and_software_bars_in_each_mode` 覆盖四图同屏下该图的可见边界、SVG 六路径及软件六柱中心像素、背景、单 token 覆盖。首次编译 `apex-runtime` 时 rustc 报 `STATUS_ACCESS_VIOLATION`，不计为测试结果；未改代码原命令重试通过。日志 `target/crema-parity/P0-027-theme-ops-visual-{windows,retry-windows}.log`、`target/crema-parity/P0-027-clippy-windows.log`。

| 模式 | Chart5 | Canvas/Surface/Layer/Overlay 最小对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#9d2c53` | 6.3279:1 | 4.5:1 |
| Dark | `#ff9eb9` | 6.1846:1 | 4.5:1 |
| High contrast | `#ffbbd2` | 11.3827:1 | 7:1 |

仅验收 Chart5；GPU 提交数是演示数据，不是实际 GPU 性能测量。既有工作台黄金图仅检查、未更新，不作为 L1 组件黄金图证据。
