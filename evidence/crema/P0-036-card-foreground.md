# P0-036 · card-foreground

ID: L2/token/card-foreground

实现: `crates/apex-components/src/theme.rs:215,233,544,614,685` 三模式 `CardForeground`；`crates/apex-components/src/widgets/layout.rs:41-59` 将 Card 自有标题配到 `Layer`。此前实际底色是 `Surface`，与附录 B 的 Layer 映射不符；现在仅 Card 使用 Layer，Panel 保留 Surface。`crates/apex-components/src/theme_editor.rs:219` 验证真实配对。

已读：Token CSV 本行、附录 B §6.3、`parity/shadcn-ui.md` 主题配对、Card 与 Panel 的共享布局、`theme_for`/`Ui::set_theme`、retained paint、工作台 ComponentLab 的三个 Card 入口与旧基线协议。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，600×200 @ 1.0 离屏 retained scene、Cantarell 裁剪字体夹具。在 Apex 根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test theme_foreground --test widgets --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 42 项通过（单元 30、前景 1、主题 7、V6 2、组件 2），0 失败；格式及严格 Clippy 通过。`card_foreground_is_paired_with_layer_and_repaints_its_title` 对 3 模式实际卡片四边范围、字形 tint、原地主题替换、Panel 隔离、调用方 footer 字色及 CSS/JSON 往返断言。故意将前景设为底色会被验证器拒绝。实测对比度 **14.8589 / 10.2879 / 18.9576 : 1**（门槛 4.5 / 4.5 / 7）。卡片 body/footer 仍由调用者编排。Layer 变更影响组件实验室的旧像素，不更新未审查的基线。 日志 `target/crema-parity/P0-036-card-foreground-{windows,clippy}.log`。

仅验收 L2 token，不计 L1 组件级黄金图或其他组件维度。
