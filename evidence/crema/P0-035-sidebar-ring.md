# P0-035 · sidebar-ring

ID: L2/token/sidebar-ring

实现: `crates/apex-components/src/theme.rs:213,230,539,608,678` 定义三模式 `SidebarRing` 与 CSS 名；`crates/apex-components/src/paint.rs:826` 只替换侧栏项的 2 DIP 外环，保留 1 DIP 内环和普通控件焦点色；`crates/apex-components/src/theme_editor.rs:269` 检查外环对五个相邻色。

已读：Token CSV 本行、附录 B §6.3、`parity/shadcn-ui.md` 的 token 规格、`widgets/navigation.rs` 侧栏项、`focus.rs:187`、`apex-runtime/src/keyboard.rs` Tab/Shift+Tab 路径、`paint.rs` 与 `tests/widgets_navigation.rs`。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 48 项通过（单元 30、主题 7、V6 2、导航 9），0 失败；格式及严格 Clippy 通过。`sidebar_ring_follows_enabled_focus_in_three_modes` 验证 Tab 对应的正序/逆序焦点 API 跳过禁用项，外环随焦点移动不残留；四边及内环位置正确，横向控件仍用 `Focus`。两种 CSS 导出与 JSON override 生效，故意设为背景色会报对比度问题。与侧栏、选中、悬停、按下底色及内环相邻色的最小比分别为 **6.2187 / 5.6310 / 8.7140 : 1**（门槛 4.5 / 4.5 / 7）。 日志 `target/crema-parity/P0-035-sidebar-ring-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
