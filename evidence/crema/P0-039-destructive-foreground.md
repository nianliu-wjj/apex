# P0-039 · destructive-foreground

ID: L2/token/destructive-foreground

实现: `crates/apex-components/src/theme.rs` 定义三模式 `ColorToken::DestructiveForeground` 及 CSS 名；`widgets/mod.rs:241,249` 供危险按钮、错误态按钮和 Danger 状态横幅使用；`theme_editor.rs` 检查其与 Danger 表面配对。Danger 作为其他表面的文字颜色不受影响。

已读：Token CSV 本行、附录 B §6.3、`crema/parity/shadcn-ui.md` 危险操作规格；Apex `widgets/{mod,layout,display}.rs`、`paint.rs` 和主题/组件测试。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 45 项通过（单元 30、前景 4、主题 7、V6 2、组件 2），0 失败；格式及严格 Clippy 通过。`destructive_foreground_follows_danger_fill_and_preserves_disabled_priority` 校验实际危险/按下/错误底色上的字形、禁用优先级、Primary 隔离及 CSS/JSON 独立覆盖；实测 **7.0263 / 9.6354 / 8.1050 : 1**（门槛 4.5 / 4.5 / 7）。 日志 `target/crema-parity/P0-039-destructive-foreground-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
