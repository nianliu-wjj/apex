# P0-023 · chart-1

ID: L2/token/chart-1

实现: `crates/apex-components/src/theme.rs:189,480,537,595` 新增 `ColorToken::Chart1`，三个模式末尾追加颜色，保持既有索引；`src/ui/fps_bar.rs:352` 的实际帧耗时图用它绘制预算内的数据柱，超预算仍用 Warning/Danger。`theme_editor.rs:227,357` 和 `tokens.rs:493` 用一致的 `--apex-color-chart-1` 导出；编辑器覆盖值会参与对比度审计并随主题保存。共享 CSV 的 `maps_to` 是只读的，本映射由代码及此证据给出。

已读：Token CSV `chart-1`；`D:/Crema/docs/crema/CREMA-PARITY.md:281,350,607,705`、`parity/shadcn-ui.md:25,29`；`docs/apex/GAP-ANALYSIS.md:1284,1299`；Apex 主题、TokenSet、FpsTracker 及柱状图软件渲染。现况差异：原数据柱使用 Success，未有独立 `chart-1`。回归发现主题名 `dark` 被误识别为 JSON 字段，修复 `theme_editor.rs:388` 的字段定位并保留该用例。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，Apex 根目录；柱状图使用离屏软件绘制、设备比例 1.0：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
$env:APEX_WORKBENCH_GOLDEN='check'
cargo fmt --all --check
cargo clippy --locked -j 1 -p apex-components -p apex-runtime -p apex-workbench --all-targets --all-features -- -D warnings
cargo test --locked -j 1 --workspace --all-features --test theme_tokens --test v6_theme_editor_and_state_matrix --test theme --test ui_modules --test workbench_visual -- --nocapture
```

结果: 16 个测试通过，0 失败；格式和三 crate 严格 Clippy 通过。`chart_1_meets_contrast_on_plot_surfaces_in_all_three_modes` 逐模式核验 Canvas/Surface/Layer/Overlay 的最小值，并查证两个 CSS 导出、JSON 回读失败对比度覆盖；`telemetry_trend_paints_chart_1_with_each_theme_and_retains_budget_colors` 在三主题的软件帧内读取预算内、预警、过预算各一根柱子中心，逐像素精确匹配 `Chart1/Warning/Danger`，不是仅查询 token。现有 12 张工作台黄金图检查通过，未更新，且不计组件四主题视觉。命令输出见 `target/crema-parity/P0-023-{palette-ui,clippy}-windows.log`。

| 模式 | Chart1 | 四个绘图背景最小对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#00674c` | 6.0668:1 | 4.5:1 |
| Dark | `#87e1ac` | 7.6405:1 | 4.5:1 |
| High contrast | `#80ffbd` | 14.5223:1 | 7:1 |

自定义覆盖可改变颜色；不将任意用户配色自动判为合规。本批仅验收 `chart-1`，不涉及别的图表 token、主题档案、组件视觉项或 Winc 性能门禁。
