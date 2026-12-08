# P0-006 · Shimmer · 功能

ID: L1/Shimmer/function

实现: `crates/apex-components/src/widgets/display.rs:118`（`widgets::Shimmer` 的 active/phase 与静态 Skeleton 降级）、`crates/apex-components/src/paint.rs:116`（仅可见的动画请求下一帧，1200 ms 时间相位）、`crates/apex-runtime/src/view.rs:375`（窗口帧调度）、`crates/apex-runtime/src/accessibility.rs:180`（装饰节点不进入可访问性树）。

Windows 11 x86_64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-runtime -p apex-test --all-features --test accessibility --test shimmer shimmer_
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --all-features --lib --test accessibility --test shimmer
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。日志 `target/crema-parity/P0-006-{targeted,regression,clippy}-windows.log`。

结果: 定向 3 项通过；相关回归 75 项通过、0 失败（30 组件单元 + 33 运行时单元 + 10 AccessKit + 2 软件渲染）。格式和全工作区 Clippy 均通过。

| 测试 | 可复核行为 |
| --- | --- |
| `shimmer_samples_phase_and_wraps_after_1200ms_despite_dropped_frames` | 0 与 ¼ 周期偏移的像素不同；跳到 1500 ms 与 ¼ 周期的初始像素一致，2400 ms 精确复现初始图；验证小于节拍间隔不重绘、负偏移回绕及 NaN |
| `shimmer_inactive_and_reduced_motion_match_static_skeleton_without_submissions` | active 关闭或配置减弱动态效果时像素等于现有静态骨架，时钟前进 30 秒不增加软件帧；解除后恢复 |
| `shimmer_visible_only_deadline_and_reduced_motion_preserve_accessibility_tree` | 装饰节点不可聚焦也未投影至 AccessKit；宿主偏好、移出视口和卸载均取消帧 deadline，恢复不产生虚假的语义变化 |

只回写功能格；软件像素关系断言不作为四主题黄金图；没有验证原生 OS 自动派发减弱动态效果或硬件帧延迟。
