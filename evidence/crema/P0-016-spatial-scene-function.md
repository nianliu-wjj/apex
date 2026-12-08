# P0-016 · SpatialScene · 功能

ID: L1/SpatialScene/function

实现: `crates/apex-core/src/spatial.rs:3,29`（共享 CPU 透视投影及裁剪面，保留 `apex_render::Camera3D`）；`crates/apex-components/src/widgets/spatial_scene.rs:24,45,78`（`widgets::SpatialScene` 专用视图，具名容器、深度排序、视口裁剪和稳定键子节点）。

已读：组件 CSV `SpatialScene` 行、`D:/Crema/docs/crema/CREMA-PARITY.md:120,340,559`、`SESSION-CONTEXT.md:296` 与只读 `parity/conformance.md:313`；Apex 的 `docs/apex/GAP-ANALYSIS.md:1130–1141`、`apex-render` 原 CPU 透视、Element 裁剪/命中、保留树、AccessKit 与 Headless Harness。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --all --check
cargo test --locked -j 2 -p apex-core -p apex-render -p apex-runtime -p apex-test --lib --test spatial_scene --test v6_effects_particles_spatial --test p1_effects_projection_and_16_blends --test accessibility --all-features --no-fail-fast
cargo test --locked -j 2 -p apex-components -p apex-render --doc --all-features
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令；日志 `target/crema-parity/P0-016-{fmt,targeted,doc-nonincremental,clippy}-windows.log`。文档测试的增量编译先遇到 rustc `0xc0000005`、再遇到 COFF 对象无法链接，原始故障日志保留；关闭增量编译后通过。

结果: 70 项相关测试通过、5 项 GPU 测试未在该命令中执行，14 项文档测试通过，0 失败；格式与严格 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `camera_projects_finite_coordinates_and_enforces_depth_planes` (`crates/apex-core/src/spatial.rs:58`) | 投影中心、比例及近/远面边界；拒绝零/非有限坐标或尺寸。 |
| `spatial_scene_projects_paints_and_dispatches_nearest_card_without_remounting` (`crates/apex-test/tests/spatial_scene.rs:25`) | 软件输出与命中使用同一排序；更新深度交换前后景并保留节点，静止时无新帧。 |
| `spatial_scene_culls_invalid_cards_and_clips_remaining_paint_and_hits` (`crates/apex-test/tests/spatial_scene.rs:80`) | 不挂载视锥外、无效及视口外卡片；部分可见卡片的绘制和输入均被视口裁剪。 |
| `spatial_scene_exposes_named_group_with_only_visible_cards` (`crates/apex-runtime/tests/accessibility.rs:1420`) | AccessKit 具名 Group 内只有可见场景项。 |

只回写功能格；软件像素采样不等于四主题黄金图，也不作为 L3 的 GPU 或降级平台证据。
