# P0-022 · ParticleSystem · 功能

ID: L1/ParticleSystem/function

实现: `crates/apex-components/src/widgets/particle_system.rs:23,49,121,146` 提供 `ParticleEmitter` / `ParticleSystem::view`，带上限和 seed 的连续发射与初始 burst；默认语义是 `Presentation`，保留同 key 且配置相同的模拟，减少动态效果、不可绘制或离开可视区时暂停。`crates/apex-scene/src/particles.rs:69,108,171` 管理生命周期和淡出，`crates/apex-scene/src/graph.rs:294,557` 将粒子收集成稳定节点上的裁剪四边形序列，而非每粒一个 UI 节点。软件混合使用 `crates/apex-software/src/raster.rs:13,41` 的 sRGB 字节阈值表，保持原舍入规则，避免像素热循环逐通道调用 `powf`。没有新增依赖，未挂载粒子组件时不调度粒子帧。

已读：组件 CSV `ParticleSystem`；Crema `CREMA-PARITY.md:45,142,519,564,672,703`、`SESSION-CONTEXT.md:359`；Apex `docs/apex/GAP-ANALYSIS.md:1130–1141`、`docs/apex/PERFORMANCE-OPTIMIZATION.md:689,696,818`；`apex-render` 原粒子模型、`apex-scene` 普通与剔除收集、`apex-components` 动画时钟/挂载/重建/卸载及软件混合路径。差异：已有渲染模型没有组件视图或运行时调度；旧可选范围叙述不作为排除依据。

复现: 2026-12-09，Windows 11 x86-64 25H2 build 26300.7760，Intel Core i7-14700HX，Rust 1.96.1 MSVC，Apex 根目录：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo fmt --all --check
cargo clippy --locked -j 1 --workspace --all-targets --all-features -- -D warnings
cargo test --locked -j 1 -p apex-software --all-features
cargo test --locked -j 1 -p apex-scene -p apex-test -p apex-render -p apex-runtime --all-features --test scene --test v6_effects_particles_spatial --test p1_effects_projection_and_16_blends --test particle_system --test accessibility --test animated_layout --no-fail-fast
cargo test --locked -j 1 -p apex-components --doc --all-features particle_system
$env:APEX_WORKBENCH_GOLDEN='check'
cargo test --locked -j 1 --workspace --all-features --test workbench_visual --test workspace_no_pub_fields
cargo test --release --locked -j 1 -p apex-test --all-features --test particle_system particle_system_10k_software_frame_budget -- --exact --ignored --nocapture --test-threads=1
```

结果: 10,000 粒子软件 release 离屏 CPU 帧预算复测通过；软件后端 16 个像素、边界和回归测试通过。全工作区严格 Clippy 与格式检查通过。 定向行为回归 35 通过、0 失败、仅 opt-in 计时测试在普通测试中跳过（release 已单独通过）；API doctest、跨 crate 字段架构门禁及 12 张既有工作台黄金图检查通过，未更新基线。日志 `target/crema-parity/P0-022-{targeted,software,clippy,doc,workbench-golden}-windows.log`。

| 用例 | 实测断言 |
| --- | --- |
| `particle_system_renders_clipped_seeded_burst_and_expires_without_waking`（`crates/apex-test/tests/particle_system.rs:17`） | ManualClock/Harness 断言两粒上限、视图矩形外无颜色、随时间移动、节点身份保留；生命耗尽回到白色，随后空闲及卸载无待绘帧。 |
| `particle_system_is_decorative_and_pauses_while_reduced_or_out_of_view`（`crates/apex-runtime/tests/accessibility.rs:1747`） | 连续发射只增至上限；装饰节点不进 AccessKit 树；减少动态效果或离开可视区清除提交与唤醒，恢复后不追补暂停时间；保留节点移除效果后取消。 |
| `particle_system_simulates_10k_particles_without_reallocating_and_spatial_view_sorts_depth`、`particle_system_clamps_actual_storage_and_handles_nonfinite_emission`（`crates/apex-render/tests/v6_effects_particles_spatial.rs:39,79`） | 10,000 粒子的容量稳定，溢出 burst 实际钳制到 100,000，非有限输入不产生无效坐标。 |
| `bounded_quad_batch_keeps_painter_order_inherited_clip_and_damage`（`crates/apex-scene/tests/scene.rs:163`） | 继承父裁剪、正常与剔除收集顺序一致、损伤正确、删除后不残留。 |
| `blend_encoding_matches_srgb_rounding_at_every_byte_transition`（`crates/apex-software/src/raster.rs:995`） | 255 个相邻字节转换边界及相邻可表示 f32，另对照 65,537 个线性光采样值；验证现有 sRGB 舍入。 |

`particle_system_10k_software_frame_budget`（`crates/apex-test/tests/particle_system.rs:84`）：640×480、DPI 比 1.0、固定 seed 42、每轮先跑 10 帧再测 60 帧，时间为同步场景至软件光栅完成。每轮结束仍有 10,000 个绘制项，不推进时钟不会重复出帧。单位 ms：

| 轮次 | p50 | p95 | p99 | 最大 |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 7.483 | 11.614 | 13.558 | 13.558 |
| 2 | 7.503 | 13.119 | 19.347 | 19.347 |
| 3 | 7.848 | 11.909 | 12.306 | 12.306 |
| 4 | 8.673 | 11.436 | 11.929 | 11.929 |
| 5 | 7.599 | 11.355 | 11.809 | 11.809 |
| 合并 300 帧 | 7.599 | 11.747 | 13.558 | 19.347 |

同一测法的修复前合并 p95 为 **24.431 ms**，超出 60 Hz CPU 预算 **16.667 ms**；修复后五轮 p95 均合格，但有个别帧超预算。日志：`target/crema-parity/P0-022-release-10k-before-windows.log`、`target/crema-parity/P0-022-release-10k-windows.log`。

本条仅计 L1 功能。离屏 CPU 预算不是 Windows 桌面实际呈现帧率、GPU/软件像素一致性或 Winc 性能门禁；未把工作台回归或装饰角色断言计入其他维度。
