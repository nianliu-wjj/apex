# P0-033 · sidebar-accent-foreground

ID: L2/token/sidebar-accent-foreground

实现: `crates/apex-components/src/theme.rs:209,529,596,664` 定义独立悬停字色及 CSS 变量；`crates/apex-components/src/paint.rs:585` 在已启用侧栏项悬停且未按下时用于字形；`crates/apex-components/src/theme_editor.rs:227` 以实际 `SidebarAccent` 底色审计。

已读：Token CSV 本行、附录 B §6.3、`parity/shadcn-ui.md:21,26`、Apex QuietButton 字色分支、背景状态、主题编辑与已有侧栏 hover 测试。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 46 项通过（单元 30、主题 7、V6 2、导航 7），0 失败；格式及严格 Clippy 通过。`sidebar_accent_foreground_styles_only_hovered_sidebar_text` 验证默认及 JSON 覆盖的实际字形 tint；切换到按下、移出和禁用时恢复各自的字色，横向选择条不使用侧栏 token。此外检查两套 CSS 导出与有意设置 1:1 对比度时的诊断。实测 Light `#1b335a` 9.6717:1、Dark `#f1f6ff` 9.8098:1、High contrast `#ecffda` 11.8217:1（门槛 4.5/4.5/7）。 日志 `target/crema-parity/P0-033-sidebar-accent-foreground-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
