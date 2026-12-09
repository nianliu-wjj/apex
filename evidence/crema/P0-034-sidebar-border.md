# P0-034 · sidebar-border

ID: L2/token/sidebar-border

实现: `crates/apex-components/src/theme.rs:211,534,602,671` 定义三模式侧栏描边及 CSS 变量；`crates/apex-components/src/widgets/navigation.rs:40` 通过 `Element::ring_token` 给导航栏绘制 1 DIP 描边；`crates/apex-components/src/theme_editor.rs:219` 校验相邻侧栏底色和 Canvas。

已读：Token CSV 本行、附录 B §6.3、`parity/shadcn-ui.md:23,26`、Apex `navigation_view`、`Element::ring_token`、`paint.rs` 边框四边绘制及 `ThemeDocument` 色对审计。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 47 项通过（单元 30、主题 7、V6 2、导航 8），0 失败；格式及严格 Clippy 通过。`sidebar_border_outlines_only_the_rail_in_three_modes` 断言四条 1 DIP 实际场景 quad 位于导航栏边缘并且不绘制到面板上沿；检验 CSS、JSON 覆盖重新绘制、故意覆盖为底色产生低对比度诊断。取 Sidebar 和 Canvas 更低的对比度：Light `#546783` 5.0675:1、Dark `#a5bbd7` 8.7539:1、High contrast `#fff48a` 17.5882:1（门槛 4.5/4.5/7）。 日志 `target/crema-parity/P0-034-sidebar-border-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
