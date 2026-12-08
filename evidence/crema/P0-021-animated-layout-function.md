# P0-021 · AnimatedLayout · 功能

ID: L1/AnimatedLayout/function

实现: `crates/apex-components/src/widgets/animated_layout.rs:18,48,136,186` 提供 FLIP 视图和定时 API，按布局容器保存直接带 key 子项的稳定矩形，以当前插值矩形重定向。`crates/apex-components/src/tree.rs:864,940,1118` 管理挂载、取消和卸载；`crates/apex-components/src/paint.rs:82,207,356` 在求解目标布局后只投影受影响的子树，绘制、命中和语义使用同一几何。起始和新入节点直接落位，移除时清理轨道，滚动位移与布局轨道独立；减少动态效果、零时长和不可绘制窗口停止调度。

已读：组件 CSV `AnimatedLayout`；Crema `CREMA-PARITY.md:118,339,519,558,703`、`SESSION-CONTEXT.md:205–211,426`；Apex `docs/apex/APEX.md:255–258,2592,3666`、`docs/apex/GAP-ANALYSIS.md:121–124,807–810`、`docs/apex/IMPLEMENTATION.md:3107`；`apex-runtime` 的 `LayoutTransition`、`FlipAnimator`，以及 `apex-layout` 求解、`apex-components` reconciliation/绘制/虚拟列表和 AccessKit 桥。差异：原有两个 runtime 原语需手动记录首尾矩形，不能证明布局视图自动过渡。

复现: 2026-12-09，Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，Apex 根目录：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo fmt --all --check
cargo clippy --locked -j 1 -p apex-components -p apex-runtime -p apex-test --all-features --lib --test animated_layout --test animated_container --test accessibility --test transition --test v4_animation_gestures --test virtual_list --test virtual_table -- -D warnings
cargo test --locked -j 1 -p apex-test -p apex-runtime --all-features --test animated_layout --test animated_container --test accessibility --test transition --test v4_animation_gestures --test virtual_list --test virtual_table --no-fail-fast
$env:APEX_WORKBENCH_GOLDEN='check'
cargo test --locked -j 1 --workspace --all-features --test workbench_visual
```

结果: 定向行为及回归 39 通过、0 失败、0 跳过；格式与严格 Clippy 通过。`workbench_visual_matrix` 单独通过，比对现有 12 张工作台 PNG，未更新基线。日志 `target/crema-parity/P0-021-{animated-layout,clippy,workbench-golden}-windows.log`。

| 用例 | 实测断言 |
| --- | --- |
| `animated_layout_retargets_rendered_keyed_children_after_reflow`（`crates/apex-test/tests/animated_layout.rs:19`） | 手动时钟在 50 ms 验证盒子 `(0,44,80,60)`、软件绿色像素、移动按钮的命中边界；额外布局不重启原轨道，反转当帧连续、最终同一节点。运行中切到零时长直接到目标，删除后不再出帧。 |
| `animated_layout_keeps_scroll_anchoring_and_snaps_new_rows`（同文件 `:137`） | 插入项直接出现，旧项保留身份，滚轮偏移 30 DIP 与 FLIP 插值叠加，最终点击命中新位置，随后空闲不出帧。 |
| `animated_layout_reflows_once_and_preserves_the_focused_semantic_node`（`crates/apex-runtime/tests/accessibility.rs:1643`） | 具名 `Group`；重排只增加一次求解，动画采样只遍历两个受影响节点。AccessKit 的焦点 ID 不变，横向范围从 0–60 经 20–100 到 40–140。减少动态效果及撤销包装直接落位并清除唤醒。 |

本条只计 L1 功能。文本保留目标换行和自然字形大小，不做子树纹理缩放；进出场不由 FLIP 包装执行。工作台仅使用既有通道容差作回归，不是组件四主题黄金图；未在本条验收 GPU、完整交互／键盘／a11y 或性能门槛。
