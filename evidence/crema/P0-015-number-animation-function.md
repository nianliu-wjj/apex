# P0-015 · NumberAnimation · 功能

ID: L1/NumberAnimation/function

实现: `crates/apex-components/src/widgets/number_animation.rs:21,73,155`（`widgets::NumberAnimation` 公开视图；起止值、时长、精度、自定义格式、受控取消、一次性完成事件；语义文本）；`crates/apex-components/src/paint.rs:68,117`（宿主时钟、布局和绘制失效及空闲停调度）；`crates/apex-runtime/src/animation_v2.rs:811`（保留原采样 API，与视图共用插值）。

已读：组件 CSV `NumberAnimation` 行、`D:/Crema/docs/crema/CREMA-PARITY.md:117,338,556`、`SESSION-CONTEXT.md:296`，只读参照 `parity/naive-ui.md:56` 与 `CREMA-REA-ANALYSIS.md:155786–155801`；Apex 的手动数字采样、Element 文本测量和失效、Ui 保留树/宿主时钟、AccessKit 与 Headless Harness。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo fmt --all --check
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --lib --test number_animation --test v4_animation_gestures --test shared_element --test accessibility --all-features --no-fail-fast
cargo test --locked -j 2 -p apex-components --doc --all-features
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令；日志 `target/crema-parity/P0-015-{fmt,targeted,doc,clippy}-windows.log`。

结果: 95 项相关测试、13 项文档测试通过，0 失败；格式与严格 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `number_animation_mounts_updates_and_completes_once_then_idles` (`crates/apex-test/tests/number_animation.rs:15`) | ManualClock 验证起点、中点、终点显示；SceneQuery 保留同一文本节点、数字增位触发布局并改变软件输出；格式更新不重播，负向更新、取消和卸载不会错误触发完成；结束后无新帧。 |
| `number_animation_accesskit_reduces_motion_without_live_intermediate_values` (`crates/apex-runtime/tests/accessibility.rs:1362`) | 非有限起点回退，格式化语义值正常更新；减少动态效果立即以准确终点结束，保留同一个 Label，无 Tab 停靠与动态播报。 |
| `number_animation_model_preserves_duration_across_disabled_run_and_finite_extremes` (`crates/apex-runtime/tests/v4_animation_gestures.rs:263`) | 减少动态效果不改变下一次原始时长；有限端值之差溢出时仍正确插值并精确到达终点。 |

只回写功能格；软件输出变化不是组件黄金图，语义树检查不是原生屏幕阅读器实测。
