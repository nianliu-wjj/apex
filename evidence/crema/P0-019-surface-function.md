# P0-019 · Surface · 功能

ID: L1/Surface/function

实现: `crates/apex-components/src/widgets/surface.rs:10,16,23`（公开的可替换解码帧模型与主题占位）；`crates/apex-components/src/paint.rs:229,621`（内容区、原始纹素坐标与祖先裁剪）；`crates/apex-components/src/tree.rs:985`（仅 Bitmap 分配身份改变时标记绘制）；`crates/apex-runtime/src/accessibility.rs:216`（非交互 Image 语义）。帧复用 `apex-scene::Bitmap` 的共享不可变像素与尺寸校验，不另行复制字节。

已读：组件 CSV `Surface`、原生 CSV `gpui.core.surface` / `gpui.render.surfaces` 及相关平台项；Crema `CREMA-PARITY.md:122,515,562`、`SESSION-CONTEXT.md:296`、`parity/platform-scope.md:105,110,163`；Apex `docs/apex/IMPLEMENTATION.md:1878–1886`、`docs/apex/APEX.md:2769–2794`、`crates/apex-runtime/src/pacer.rs:194–226` 与现有场景、软件渲染、AccessKit、Harness 路径。旧参考文档未把解码帧当独立通用组件，现按 Apex 台账提供；运行时 `RenderSurface` 仍是宿主像素缓存，不是组件或原生交换链。

复现: 2026-12-09，Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，Apex 根目录：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo fmt --all --check
cargo test --locked -j 1 -p apex-test -p apex-runtime --all-features --test surface --test accessibility --test m5_pacer_multiwindow --no-fail-fast
cargo clippy --locked -j 1 -p apex-test -p apex-runtime --all-features --test surface --test accessibility --test m5_pacer_multiwindow -- -D warnings
```

结果: 26 通过、0 失败、0 跳过；格式和严格 Clippy 通过。首次暴露了无文字节点未记录内容区，导致首帧写入不渲染；补齐 Image 几何后同一断言通过。日志 `target/crema-parity/P0-019-surface-recheck-windows.log`、`P0-019-clippy-windows.log`。

| 用例 | 实测断言 |
| --- | --- |
| `surface_replaces_clipped_frames_and_returns_to_themed_placeholder`（`crates/apex-test/tests/surface.rs:12`） | 1.5× 软件帧比较：原始红绿纹素不因父级裁剪而重缩放；同尺寸替换为透明/蓝、透明显示主题底色，清空逐像素恢复；节点身份不换、没有绘制项累积、重复发布同一分配和空闲都不出帧。 |
| `surface_exposes_one_noninteractive_image_across_frame_updates`（`crates/apex-runtime/tests/accessibility.rs:1478`） | AccessKit Image 名称、物理尺寸、无焦点动作或伪子节点；帧替换无语义噪声；零宽时移除语义和像素。 |
| `render_surface_reuses_bitmap_until_size_or_revision_changes`（`crates/apex-runtime/tests/m5_pacer_multiwindow.rs:73`） | 既有宿主像素缓存回归：相同尺寸/修订号复用，修订改变才重新生成。 |

只验收发布已解码帧与占位的 L1 功能。未验收实时解码、原生子画面交换链、零拷贝或 GPU 窗口像素；未将软件像素断言写成黄金图通过，未回写其它维度、L3 或 L4。
