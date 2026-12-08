# P0-010 · SharedElement · 功能

ID: L1/SharedElement/function

实现: `crates/apex-components/src/widgets/shared_element.rs:20`（`widgets::SharedElement`：起止矩形、单一 keyed 内容、可控进度、曲线和时长）、`:122`（自动插值、从当前盒子中断/反转、减少动态效果时跳终态）、`crates/apex-components/src/tree.rs:801`（生命周期）、`crates/apex-components/src/paint.rs:67`（布局前采样，参与正常绘制/命中）、`:123`（统一动画截止时间）；`apex-runtime` 也公开此组件。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-test --test shared_element -p apex-runtime --test accessibility --all-features shared_element
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。日志 `target/crema-parity/P0-010-{targeted,clippy}-windows.log`。

结果: 3 项定向测试通过、0 失败；格式和全工作区 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `shared_element_retargets_and_reverses_one_live_subtree` | Headless、ManualClock、SceneQuery 核对位置和尺寸插值、软件像素和当前命中矩形；父容器重排/更改终点和反向不中跳，始终只挂载一次；结束后不再渲染。 |
| `shared_element_controlled_progress_uses_curve_and_exact_endpoints` | 显式进度经过非线性曲线，越界/NaN 与零时长有确定端点，可控模式不自调度。 |
| `shared_element_projects_one_focused_target_then_snaps_under_reduced_motion` | AccessKit 在过渡中只投影同一个有名按钮，ID、焦点不变；启用减少动态效果后立即定位到终点，后续改目标也直达，卸载不留待绘制帧。 |

只验收功能格。端点是同一个有界父容器中的逻辑像素矩形，重排后的终点由调用者提供；不宣称支持跨窗口配对、自动采集任意路由的端点或原生 GPU/刷新率验收。软件像素断言不等于四主题黄金图。
