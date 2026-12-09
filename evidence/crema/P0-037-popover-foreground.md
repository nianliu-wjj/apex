# P0-037 · popover-foreground

ID: L2/token/popover-foreground

实现: `crates/apex-components/src/theme.rs:217,236,549,620,692` 定义三模式语义前景并导出 CSS；`crates/apex-components/src/overlay.rs:503,511` 将 Popover 标题配对到 Overlay 底色，Dialog 等仍保持 Surface/Text；`crates/apex-components/src/theme_editor.rs:221` 验证配对。

已读：Token CSV 本行、附录 B §6.3、`crema/parity/shadcn-ui.md` 的变量与弹层规格；Apex `overlay.rs` 的 OverlayRoot、`overlay_surface` 与现有组件/主题测试。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 43 项通过（单元 30、前景 2、主题 7、V6 2、组件 2），0 失败；格式及严格 Clippy 通过。`popover_foreground_tracks_overlay_without_restyling_dialog` 验证实际面板填充、标题字形、保留树上的三模式切换、独立 CSS/JSON 覆盖以及 Dialog 与自定义正文不被重染。配对对比度 **15.7796 / 11.0874 / 17.9852 : 1**（门槛 4.5 / 4.5 / 7）。 日志 `target/crema-parity/P0-037-popover-foreground-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
