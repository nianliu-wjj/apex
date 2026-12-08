# P0-009 · SplashScreen · 功能

ID: L1/SplashScreen/function

实现: `crates/apex-components/src/widgets/splash.rs:31`（`widgets::{SplashScreen, SplashEvent}`；单次 Skip/Finish、进度输入、标题与副标题、保留原内容的启动层）、`:85`（模态视图和进度条），`crates/apex-components/src/focus.rs:99`（仅声明的启动层自动陷阱和恢复焦点），`crates/apex-runtime/src/keyboard.rs:104`（模态快捷键优先级），`crates/apex-app/src/instance.rs:294`（与 `APEX_REVEAL_BUDGET_MS`、`run_view_with_observer` 接线）。普通启动路径未强行开启 SplashScreen。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-app --test startup_splash -p apex-runtime --lib --test accessibility --all-features splash
cargo test --locked -j 2 -p apex-components -p apex-app -p apex-runtime --all-features --lib --test instance_cases --test startup_splash --test accessibility --no-fail-fast
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。日志 `target/crema-parity/P0-009-{targeted,regression,clippy}-windows.log`。

结果: 4 项定向测试通过；87 项相关回归通过、0 失败；格式和全工作区 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `splash_pointer_skips_only_through_the_visible_action` | Headless 软件渲染、SceneQuery 核对全窗口启动层、品牌文案、进度及鼠标命中；背景不可点、只触发一次 Skip、揭幕复用内容节点并撤销定时任务。 |
| `splash_reveal_budget_releases_even_unskippable_content_exactly_once` | ManualClock 在预算 25 ms 的前一时刻不结束，到点结束不可跳过层并发出 Finish；无后续重绘，宿主独立负责实际就绪。 |
| `splash_keys_stay_inside_modal_and_restore_previous_focus` | Tab/Shift+Tab 陷阱、Enter/Space/Escape 优先于全局键表、长按和不可跳过分支不能绕过；拒绝非有限进度、负数归零、1.0 结束、关闭后不重开、焦点还给原控件。 |
| `splash_projects_named_modal_and_progress_without_background_actions` | AccessKit 可见模态 Dialog 的名称与焦点、只读 ProgressIndicator 数值 0..1，揭幕前排除背景操作，揭幕后恢复。 |

只验收功能格。未把 Headless 像素、系统桥投影或模拟定时器当作四主题黄金图、真实读屏或原生启动耗时验收。
