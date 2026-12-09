# P0-038 · secondary-foreground

ID: L2/token/secondary-foreground

实现: `crates/apex-components/src/theme.rs` 添加三模式 `ColorToken::SecondaryForeground` 和 CSS 输出；`widgets/mod.rs:245` 的 Secondary 配方连接实际绘制与独立前景；`theme_editor.rs` 检查 Subtle、SubtleHover、SubtlePressed 三个背景。差异：旧配方静止态为 Surface；依据附录 B 配对改用 Subtle，本批不回写 `secondary` 底色行。

已读：Token CSV 本行、附录 B §6.3、`crema/parity/shadcn-ui.md` 次级表面规格；Apex `widgets/{mod,inputs,display}.rs`、`paint.rs`、`theme_editor.rs` 及主题/retained 测试。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
cargo test --locked -j 1 -p apex-components --all-features --test retained button_recipe_reacts_to_pointer_in_a_paint_only_update -- --exact
```

结果: 44 项通过（单元 30、前景 3、主题 7、V6 2、组件 2），0 失败；格式及严格 Clippy 通过。`secondary_foreground_tracks_live_button_states_without_restyling_ghost` 实测静止/悬停/按下/指针移出时填充和字形，验证 Ghost、选中、禁用、加载配色及 CSS/JSON 独立覆盖；三态最低对比度 **11.1863 / 6.9281 / 10.1874 : 1**（门槛 4.5 / 4.5 / 7）。另有 `button_recipe_reacts_to_pointer_in_a_paint_only_update` 1 项通过，验证底色不触发布局。 日志 `target/crema-parity/P0-038-secondary-foreground-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
