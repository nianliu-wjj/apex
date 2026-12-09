# P0-032 · sidebar-accent

ID: L2/token/sidebar-accent

实现: `crates/apex-components/src/theme.rs:207,524,590,657` 增加侧栏专用悬停底色与 CSS 变量；`crates/apex-components/src/paint.rs:537` 仅导航侧栏项使用；`crates/apex-components/src/theme_editor.rs:228` 按实际悬停字色审计。

已读：Token CSV 本行、附录 B §6.3、`parity/shadcn-ui.md:21,26`、Apex 导航项创建、`Ui::pointer_style`、QuietButton 背景优先级及 ThemeDocument 反序列化。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 45 项通过（单元 30、主题 7、V6 2、导航 6），0 失败；格式及严格 Clippy 通过。`sidebar_accent_colors_hover_without_changing_pressed_or_disabled_fill` 比较导航和横向选择条真实场景 quad，涵盖选择项悬停、按下、移出、禁用及 JSON 覆盖；`sidebar_foreground_meets_contrast_and_reaches_navigation_glyphs` 同时验证未选中项的悬停。CSS 两条路径均输出专用变量；故意覆写为同字色时报告低对比度。与该批实际悬停字色的对比度：Light `#d4e3f7` 10.3534:1、Dark `#293f60` 8.6328:1、High contrast `#19364f` 12.0544:1（门槛 4.5/4.5/7）。 日志 `target/crema-parity/P0-032-sidebar-accent-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
