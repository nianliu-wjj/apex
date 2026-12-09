# P0-029 · sidebar-foreground

ID: L2/token/sidebar-foreground

实现: `crates/apex-components/src/theme.rs:201,509,572,636` 提供 `ColorToken::SidebarForeground` 的三模式颜色；`crates/apex-components/src/paint.rs:585` 供导航侧栏普通及当时的悬停、按压标签消费。选中静止、禁用与横向选择条保留原语义。`crates/apex-components/src/theme_editor.rs:222,386` 检查实际底色并导出 CSS，`crates/apex-components/src/tokens.rs:493` 导出同名变量。

已读：Token CSV `sidebar-foreground`、附录 B §6.3、`parity/shadcn-ui.md:26`；Apex `navigation_view` / `selector_bar`、背景与字色状态优先级、`pointer_style`、文本字形场景、两处 CSS 导出和 ThemeDocument 对比度检查。原先共用通用 Text。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC；Apex 根目录；离屏 retained scene 600×200 @ 1.0；注册裁剪 Cantarell 并映射为 `sans-serif`，用其覆盖的 `fill` / `illi` 字形。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix --lib -- --nocapture --test-threads=1
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens --test v6_theme_editor_and_state_matrix -- -D warnings
cargo fmt --all --check
```

结果: 42 项通过（单元 30、主题 7、V6 2、导航 3），0 失败；严格 Clippy、格式通过。`sidebar_foreground_meets_contrast_and_reaches_navigation_glyphs` 对三模式下未选中目的地注入状态变更，检验真实词形非空且每个 glyph quad tint、背景 quad、两个 CSS 导出、JSON 自定义色与低对比度告警；禁用、选中静止和横向选择条不受覆盖影响。初测标签超出裁剪字体字符集，导致 glyph 断言失败；改用可绘制夹具文本后通过。日志 `target/crema-parity/P0-029-sidebar-foreground-retry-windows.log`、`target/crema-parity/P0-029-sidebar-foreground-clippy.log`。

| 模式 | 字色 | 默认 | 悬停 | 按压 | 门槛 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Light | `#242f41` | 12.2265:1 | 11.0296:1 | 9.5556:1 | 4.5:1 |
| Dark | `#e0e8f6` | 13.9571:1 | 8.2710:1 | 6.5460:1 | 4.5:1 |
| High contrast | `#fffce2` | 19.2136:1 | 12.9295:1 | 9.8354:1 | 7:1 |

本项为字色 token；有单独视觉/交互 DoD 的组件格不随本项结案。P0-028 的栏底对比度断言改为对照实际普通字色并仍全部达标。
