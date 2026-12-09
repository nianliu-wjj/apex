# P0-030 · sidebar-primary

ID: L2/token/sidebar-primary

实现: `crates/apex-components/src/theme.rs:203,514,578,643` 定义独立的 `ColorToken::SidebarPrimary` 及三模式调色板；从 `crates/apex-components/src/widgets/navigation.rs:30,67` 的实际侧栏按钮进入 `crates/apex-components/src/paint.rs:539`，仅已选中且非 hover/pressed 的有效项应用。禁用优先，横向选择条继续用 `Selected`。`crates/apex-components/src/theme_editor.rs:241` 检查当前字色与背景；两种 CSS 导出都提供 `--apex-color-sidebar-primary`。

已读：Token CSV `sidebar-primary`、附录 B §6.3、`parity/shadcn-ui.md:26`；Apex `TabsModel::activate`、QuietButton 背景与字色状态、ThemeDocument 种子/覆盖及已有导航场景测试。此前侧栏与横向选择条选中背景共用 Selected。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC；Apex 根目录；离屏 retained scene 600×200 @ 1.0，Cantarell 裁剪字形夹具。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 43 项通过（单元 30、主题 7、V6 2、导航 4），0 失败；格式和严格 Clippy 通过。`sidebar_primary_marks_only_selected_destination_in_three_modes` 顺次切换两个选中目的地，断言具体按钮场景 quad、非空字形 tint、选中语义、禁用及横向选择条不受覆盖影响；两种 CSS 导出、JSON 自定义色重新绘制与低对比度诊断均经测试。日志 `target/crema-parity/P0-030-sidebar-primary-windows.log` 与 `target/crema-parity/P0-030-sidebar-primary-clippy.log`。

| 模式 | 选中底色 | 与当时选中文字对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#9fbfec` | 8.3690:1 | 4.5:1 |
| Dark | `#365782` | 6.6234:1 | 4.5:1 |
| High contrast | `#003e5e` | 11.3472:1 | 7:1 |

仅验收选中底色 token；侧栏专用选中文字 token 单独验收。不是 L1 视觉、键盘或 a11y 格的完整证据。
