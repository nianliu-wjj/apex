# P0-011 · IconButton · 功能

ID: L1/IconButton/function

实现: `crates/apex-components/src/widgets/inputs.rs:57`（`widgets::icon_button_view`，固定 24/32/40 逻辑像素，方形/圆形，`BaseState`，必填名称和加载/禁用）；`crates/apex-components/src/paint.rs:631`（单行图标居中、固定盒裁剪）；`crates/apex-components/src/tree.rs:430`（语义名称与显示字形分开）；`crates/apex-runtime/src/accessibility.rs:276`（AccessKit `Busy`）。沿用按钮的实际指针、焦点和键盘路由。

已读：`CREMA-PARITY.md:111,333,551,703`、共享 CSV 的 `IconButton` 行及 `parity/component-gallery.md`；Apex `widgets/{inputs,mod}.rs`、`element.rs`、`tree.rs`、`paint.rs`、Runtime AccessKit/键盘及 Harness/SceneQuery。接手时附录 B 文档格为 ✅，同行却注明没有独立配方，CSV 的 ◐ 为准；未使用 Crema 截图作为证据。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-test --test icon_button -p apex-runtime --lib --test accessibility --all-features --no-fail-fast icon_button
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --all-features --lib --test accessibility --test code_editor --test icon_button --test shared_element --no-fail-fast
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。日志 `target/crema-parity/P0-011-{targeted,regression,clippy}-windows.log`。

结果: 3 项定向测试通过；关联 crate 回归 88 项通过，0 失败；格式与严格 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `icon_button_three_sizes_eight_states_keep_bounds_and_activation_rules` | 软件 Harness/SceneQuery 校验 3 尺寸 × 8 态的尺寸、角色、填充和居中字形；方角/圆角、真实点击焦点环、禁用和加载不激活，ManualClock 前进后无待绘制帧。 |
| `icon_button_keyboard_skips_blocked_controls_and_activates_once_per_key` | 宿主 Tab / Shift+Tab 顺序，跳过禁用/加载，Enter / Space 各激活一次，忽略重复键。 |
| `icon_button_requires_a_name_and_projects_controlled_loading` | 空白名称拒绝；AccessKit 使用去除前后空白的名称，不暴露图标或省略号；控制状态更新保留身份、投影 busy/disabled/selected，且请求激活受限。 |

只回写功能格。圆形仍使用相同的方形点按区域；加载显示静态省略号，不额外调度。此功能矩阵不是人工审核的四主题黄金图，也不代表原生屏幕阅读器实测或其余四维已验收。

P0-038 将 `Variant::Secondary` 的静止底色从 `Surface` 改为 `Subtle`；随后工作区回归发现这里的 default/focus 两个断言未同步。按现有配方修正预期，保留另外六态、真实焦点环与激活断言。`cargo test --locked --workspace --all-features --test icon_button --test component_visual --no-fail-fast -- --nocapture` 功能 1/1、组件 smoke 3/3；原始输出 `target/crema-parity/P0-040-icon-smoke-recheck.log`。
