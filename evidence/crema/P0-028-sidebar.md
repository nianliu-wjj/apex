# P0-028 · sidebar

ID: L2/token/sidebar

实现: `crates/apex-components/src/theme.rs:199,504,566,629` 定义 `ColorToken::Sidebar` 的三模式独立颜色；`crates/apex-components/src/widgets/navigation.rs:30,67` 的 `navigation_view` 在实际导航栏消费该 token；`crates/apex-components/src/paint.rs:540` 让普通未选中的目的地沿用栏底色，保留禁用、按压、悬停与选中优先级。`crates/apex-components/src/theme_editor.rs:221` 检查栏底文字对比度。

已读：Token CSV `sidebar`、附录 B §6.3、`parity/shadcn-ui.md:26`；Apex 导航、Element/Paint、Theme/ThemeDocument、CSS 导出、确定性字体夹具和主题快照。原路径没有独立侧栏底色，闲置目的地使用通用 Layer。

复现: Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC；Apex 根目录；离屏 retained scene 600×200 @ 1.0，用内置 Cantarell 测试字体解析 `sans-serif`。

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo test --locked -j 1 -p apex-components --all-features --test widgets_navigation --test theme_tokens --lib -- --nocapture
cargo clippy --locked -j 1 -p apex-components --all-features --lib --test widgets_navigation --test theme_tokens -- -D warnings
cargo fmt --all --check
```

结果: 39 项通过（单元 30、主题 7、导航 2），严格 Clippy 与格式通过。`sidebar_surface_meets_contrast_and_paints_the_rail_in_three_modes` 逐模式比较 rail 和未选中目的地的场景绘制四边形与布局边界；断言不覆盖内容面板；检查两个 `--apex-color-sidebar` 导出、JSON 覆盖及低对比度告警。首次失败是 headless 夹具未把注册字体绑定到默认 `sans-serif`，修正后通过。日志 `target/crema-parity/P0-028-sidebar-retry-windows.log` 与 `target/crema-parity/P0-028-sidebar-clippy.log`。

| 模式 | Sidebar | 当前文字实测对比度 | 门槛 |
| --- | --- | ---: | ---: |
| Light | `#f1f4f9` | 14.3131:1 | 4.5:1 |
| Dark | `#181b24` | 14.7718:1 | 4.5:1 |
| High contrast | `#08090d` | 19.9012:1 | 7:1 |

仅验收底色 token；其余侧栏 token 独立验收，场景断言不代替 L1 黄金图。
