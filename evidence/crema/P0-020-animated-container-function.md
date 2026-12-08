# P0-020 · AnimatedContainer · 功能

ID: L1/AnimatedContainer/function

实现: `crates/apex-components/src/widgets/animated_container.rs:18,167,180,226` 提供专用组件、属性与完成事件；同一 key 先保留上一采样，再从当前帧重定向。`crates/apex-components/src/tree.rs:826,915,1102` 保留节点与卸载轨道；`crates/apex-components/src/paint.rs:62,71,128` 用宿主时钟采样、绘制后回调及限时唤醒。颜色在 OKLab 插值、透明度沿 `LayerSpec` 到子树、位置同步更新绘制/命中/语义；只有尺寸变化要求重新布局。起始值直接显示，零时长或系统减少动态效果直接应用最新目标；被取代、卸载的过渡不回调。

已读：组件 CSV `AnimatedContainer`；Crema `CREMA-PARITY.md:519,557,703`、`SESSION-CONTEXT.md:205–211,426`；Apex `docs/apex/APEX.md:238,255,258,2584–2592` 与 `widgets/number_animation.rs`、`widgets/shared_element.rs`、`runtime/src/animation.rs`、树/绘制/主题偏好。旧文档只有基础过渡原语，本批补独立的属性容器；自动 FLIP 布局过渡属于下一格。

复现: 2026-12-09，Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，Apex 根目录：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo fmt --all --check
cargo test --locked -j 1 -p apex-test -p apex-runtime --all-features --test animated_container --test accessibility --test shared_element --test number_animation --no-fail-fast
cargo clippy --locked -j 1 -p apex-components -p apex-test -p apex-runtime --all-features --lib --test animated_container --test accessibility --test shared_element --test number_animation -- -D warnings
```

结果: 26 通过、0 失败、0 跳过；格式和严格 Clippy 通过。日志 `target/crema-parity/P0-020-animated-container-windows.log`、`target/crema-parity/P0-020-clippy-windows.log`。

| 用例 | 实测断言 |
| --- | --- |
| `animated_container_interpolates_and_retargets_the_retained_group`（`crates/apex-test/tests/animated_container.rs:20`） | 手动时钟在 50 ms 断言 `100×80 @ (12,8)`、继续流式布局的兄弟元素和插值后的 RGB；命中随子按钮移动。反转当帧像素连续，保留同一节点。仅最新目标回调一次；零时长透明快照、移除后取消、初始/终止空闲不出帧。 |
| `animated_container_keeps_focus_and_snaps_without_reflow_for_reduced_motion`（`crates/apex-runtime/tests/accessibility.rs:1533`） | AccessKit 有名 Group 自身不可聚焦，子按钮保留焦点和身份，物理 x 从 +30 到减少动画后的 +60；位置/颜色/透明度变动未加布局求解，单次回调，零尺寸窗口无下一 deadline，非法尺寸收敛到零且不入可见树。 |

仅回写 L1 功能。透明度复用 Apex 现有继承绘制语义，不新增离屏隔离；未验收重叠图元的离屏混合、GPU、四主题黄金图或完整交互/键盘/a11y 矩阵。
