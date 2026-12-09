# P0-031 · sidebar-primary-foreground

ID: L2/token/sidebar-primary-foreground

实现: `crates/apex-components/src/theme.rs:205,519,584,650` 增加侧栏专用选中字色；`crates/apex-components/src/paint.rs:582` 在选中且非 hover/pressed 时直接着色字形。禁用优先，横向选择条仍使用 `OnSelected`；`crates/apex-components/src/theme_editor.rs:240` 审计实际选中文字与 `SidebarPrimary` 底色。

已读：Token CSV 本行、附录 B §6.3、`parity/shadcn-ui.md:26`、Apex `QuietButton` 的状态优先级、`ThemeDocument` 对比度与两条 CSS 导出路径、`widgets_navigation.rs` 的离屏场景断言。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene，Cantarell 裁剪字形夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 44 项通过（单元 30、主题 7、V6 2、导航 5），0 失败；格式及严格 Clippy 通过。`sidebar_primary_foreground_isolates_selected_glyphs_in_three_modes` 断言选中、未选中和禁用目的地的非空真实字形 tint；覆盖后侧栏实际重绘，故意设置同色时诊断 1:1 对比度，且两种 CSS 导出及横向选择条的 `OnSelected` 不回归。实测 Light `#16223a` 8.4120:1，Dark `#f3f8ff` 6.9242:1，High contrast `#f6feff` 11.0982:1（门槛分别为 4.5/4.5/7）。日志 `target/crema-parity/P0-031-sidebar-primary-foreground-{windows,clippy}.log`。

仅验收 L2 token；未产生经过人工审查的 L1 黄金图，不计组件视觉格。
