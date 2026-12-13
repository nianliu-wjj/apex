# apex-render

窗口系统无关的 `wgpu` GPU 合成器：实例化 SDF 图元管线、GPU 三角化矢量路径、字节预算纹理驻留、离屏 16 模式混合 / Dual-Kawase 背景模糊，以及设备丢失恢复状态机。

## 模块作用

本 crate 只负责「拿到一帧 `PaintItem` 列表，把它画到原生表面」，不关心窗口生命周期（`apex-platform`）与场景构建（`apex-scene`）。

- **依赖**：`apex-core`、`apex-scene`、`apex-macros`、`bytemuck`、`wgpu 27`、`thiserror`；按平台启用后端特性：Windows `dx12`、macOS `metal`、其它 Unix `vulkan`。可选 `apex-log`（`logging`）。
- **被依赖**：`apex-runtime`（`presenter.rs` 用 `GpuSurface::new_with_options` + `draw_with_damage` 驱动 GPU 呈现）。
- **模块**：`surface`、`quads`、`paths`、`compositor`、`batch_v5`、`residency` + `textures`、`retained`、`recovery`、`frame_gate`、`effects_v6` + `shadertoy`。

## 已实现功能

- **表面（`surface.rs`）**：`GpuSurface::{new, new_with_options, draw, draw_with_damage, clear, upload_atlas_dirty_rects, last_gpu_time_ms, pass_timing_supported, last_pass_gpu_time_ms, recovery_state, texture_residency_stats}`；`GpuError`（`CreateSurface`/`Adapter`/`Device`/`UnsupportedSurface`/`UnsupportedFormat`/`Scale`/`Instances`/`GradientStops`/`Extent`/`BitmapExtent`/`Acquire`/`DeviceLost`/`Poll`）；`GpuDraw::{Presented(GpuFrame), Retry, Idle}`；`GpuFrame`（`Getter`/`Setter`）暴露 `draw_calls`、`instances`、`instance_upload_bytes`、`texture_upload_bytes`、`prepare_time`、`present_time`、`sampled_pass_time`。
- **设备选择与计时**：Windows → DX12、macOS → Metal、其它 → Vulkan（`WGPU_BACKEND` 覆盖）；功耗偏好默认 `LowPower`（`WGPU_POWER_PREF=high` 覆盖）；仅 `WGPU_VALIDATION=1` 开校验层；强制 `is_srgb` 格式并映射 `CompositeAlphaMode`。丢失回调置位 `Arc<AtomicBool>`，下一次 `draw` 转 `GpuError::DeviceLost` 并推进 `GpuRecoveryMachine::on_device_lost`；支持 `TIMESTAMP_QUERY` 时每 8 帧采样一次 pass 硬件耗时并异步回读进 `last_pass_gpu_ms`。
- **SDF 图元（`quads.rs`/`quads.wgsl`）**：实例布局 `Instance { bounds, clip, top, bottom, shape }`，`shape = [radius, feather, mode, stroke]`；`mode` 覆盖纯色/垂直渐变（`0`、`5` sRGB、`6` 多停点线性）、Rgba8Srgb 纹理（`1`）、Mask8 覆盖率（`2`）、解析外阴影（`3`）、内阴影（`4`）；CPU 视口裁剪 `intersects_clip`；实例缓冲按 `count.next_power_of_two()` 分配并逐实例比较缓存，只上传变化区间。
- **矢量路径（`paths.rs`）**：`PathGeometryCache`（默认容量 256，键 `(geometry_hash, aa_bits)`，LRU）+ `CachedPathMesh::{fill_triangles, stroke_triangles}`；整帧路径 1 次 draw call，`aa_logical` 夹在 `0.25..=2.0`。
- **合批与上传（`batch_v5.rs`）**：`BatchKeyV2::new(pipeline, texture_page, clip_hash, blend, layer)` + `BatchPlannerV2::plan` → `PlannedBatch`；`StagingRingBelt`（3 帧环形暂存，`begin_frame`/`write_slice`/`reallocations`）；`PipelineCacheStore`（`APXP` magic + 适配器指纹 + FNV-1a 校验）；`AtlasUploadPlanner` + `AtlasDirtyRegion::new(page, origin, extent)`（按页合并脏矩形）。
- **纹理驻留（`residency.rs`/`textures.rs`）**：`ResidencyCache<V>`（`ensure`/`end_frame`/`retire_completed`/`stats`，默认 `DEFAULT_TEXTURE_BUDGET_BYTES = 64 MiB`）；`TextureResidencyStats` 暴露 `resident_bytes`/`hits`/`misses`/`evictions`/`deferred_count`；`Textures` 维护 `512×128`、最多 256 层 `R8Unorm` 掩码数组（`MASK_LAYER_RESERVE = 24`）；`TextureDelta::{from_bitmap, write_to_queue}` 做紧凑子矩形上传。
- **合成（`compositor.rs`）**：`blend_state_for` / `blend_mode_opcode` / `blend_rgb`（16 模式固定功能映射 + 精确 W3C CPU 实现）；`Compositor::{acquire_offscreen_slot, release_offscreen_slot, active_slot_count, composite_software_layer}`（`MAX_OFFSCREEN_EXTENT = 4096`、`MAX_OFFSCREEN_LAYERS = 8`）；`GpuCompositor` 执行 `composite.wgsl` 的 `fs_blur`（Dual-Kawase 9-tap，半分辨率）与 `fs_composite`。
- **效果层**：`ShaderEffect`（`new`/`hot_reload_wgsl`/`evaluate_cpu_twin`）+ `UniformBlock` + `EffectFallback::{Paint, Skip, Cpu}`；`SpatialView::{project_sorted, to_paint_items}` + `Scene3DNode`/`Projected3DNode`；`ShaderToyGraph`（`add_pass`/`set_uniform`/`reload_pass_source`/`validate`/`evaluate_software`）+ `ChannelSource::{None, Image, Pass, SelfFeedback}`（≤4 通道 / ≤16 uniform / 输出 ≤2048）。
- **恢复与背压**：`GpuRecoveryMachine` 状态 `Active -> Lost -> Recovering -> SoftwareFallback`；`SurfaceOptions::{with_alpha, with_vsync, with_frame_latency}`（夹到 `MAX_FRAME_LATENCY = 4`）；crate 私有 `FrameGate`（`MAX_IN_FLIGHT = 3`，重配要求 `in_flight == 0`）。

## 实现原理

### 帧编排顺序

```mermaid
flowchart TD
    A[draw_with_damage] --> B{scale 合法?}
    B -- 否 --> E1[GpuError::Scale]
    B -- 是 --> C{size 可绘制?}
    C -- 否 --> E2[Idle]
    C -- 是 --> D[device.poll]
    D --> F{设备丢失?}
    F -- 是 --> E3[DeviceLost]
    F -- 否 --> G{FrameGate.ready}
    G -- 否 --> E4[Retry]
    G -- 是 --> H[configure + acquire texture]
    H --> I{损伤区域可用?}
    I -- 是且 retained 匹配 --> J[paint_region 局部重绘]
    I -- 否 --> K[整帧重绘 + 新建 RetainedTarget]
    J --> L[Quads / Paths prepare]
    K --> L
    L --> M[主 pass: Clear 或 Load]
    M --> N{LayerSpec 需模糊/混合?}
    N -- 是 --> O[copy 到离屏槽 + Kawase + composite]
    N -- 否 --> P[retained.copy_to 交换链]
    O --> P
    P --> Q[on_submitted_work_done: 计时 + fence]
    Q --> R[present]
```

损伤局部重绘的前提（`crates/apex-render/src/surface.rs`）：

```rust
let region = damage.and_then(|damage| {
    // shortcut: path, offscreen composited layers, or transparent scenes use full redraw until partial parity is tested.
    (!has_paths && composited_layer_spec.is_none() && !items.is_empty()
        && self.config.usage.contains(wgpu::TextureUsages::COPY_DST))
    .then(|| damage_region(size, scale, damage))
    .flatten()
});
```

`damage_region` 外扩 1px，覆盖面积超过全屏 25% 时返回 `None`（整帧更便宜）；`paint_region` 在区域外按 `1/scale` pad 并插入背景色 Quad。

### 重叠安全的全局合批

```rust
// crates/apex-render/src/batch_v5.rs
for (idx, &(rect, key)) in items.iter().enumerate() {
    let mut target_batch = None;
    // 从最后一个批次倒序寻找同键批次：遇到任何与当前图元包围盒相交的异键批次立即止步，
    // 确保严格遮挡与半透明顺序。
    for b in (0..self.batches.len()).rev() {
        if self.batches[b].key == key { target_batch = Some(b); break; }
        if self.batches[b].intersects(rect) { break; }
    }
    // ... push 或开新批次
}
```

`OpenBatch::intersects` 先做 `union_bounds` 快速拒绝再逐项检查；256 张交错卡片（512 个交替图元）收敛为 2 次 draw call，覆盖其上的弹窗正确开第 3 个批次。

### 在途帧背压与完成回调

```rust
// crates/apex-render/src/frame_gate.rs
pub(crate) const MAX_IN_FLIGHT: u32 = 3;

pub(crate) fn ready(&self, reconfigure: bool) -> bool {
    let pending = self.in_flight.load(Ordering::Acquire);
    if reconfigure { pending == 0 } else { pending < MAX_IN_FLIGHT }
}
```

注释解释为何是 3 而非 2：应用层队列与 DXGI 交换链深度是两套独立队列，更窄的限制会在交换链仍有空槽时提前返回 `Retry`。`encoder.on_submitted_work_done` 在提交完成时记录耗时并调用 `fence()`，`retire_completed` 据此回收纹理与实例缓存；`before_present` 闭包仅在确有帧可提交时调用一次，`apex-runtime` 用它触发 `window.pre_present_notify()`。

## 使用方式

```rust
use apex_core::{Color, PhysicalSize};
use apex_render::{GpuDraw, GpuSurface, SurfaceOptions};
use apex_scene::DamageTracker;

fn present_once(
    window: impl Into<wgpu::SurfaceTarget<'static>>,
    items: &[apex_scene::PaintItem],
    damage: &DamageTracker,
) -> Result<(), Box<dyn std::error::Error>> {
    let options = SurfaceOptions::default().with_vsync(true).with_frame_latency(1);
    let mut surface = pollster::block_on(GpuSurface::new_with_options(window, options))?;

    let size = PhysicalSize::new(1280, 800);
    match surface.draw_with_damage(size, Color::rgb(20, 30, 40), 1.0, items, Some(damage), || {})? {
        GpuDraw::Presented(frame) => {
            println!("draws={} upload={}B", frame.draw_calls(), frame.instance_upload_bytes());
        }
        GpuDraw::Retry => { /* 稍后重试，不要紧循环 */ }
        GpuDraw::Idle => { /* 等待 resize */ }
    }
    Ok(())
}
```

`apex-platform::Window` 实现了 `HasWindowHandle` / `HasDisplayHandle`，可直接传入 `GpuSurface::new(window.clone())`。合成与合批可脱离 GPU 测试：

```rust
use apex_core::PhysicalSize;
use apex_render::{Compositor, blend_rgb};
use apex_scene::BlendMode;

let mut comp = Compositor::new();
let slot = comp.acquire_offscreen_slot(PhysicalSize::new(256, 256)).expect("slot");
comp.release_offscreen_slot(slot);
assert_eq!(blend_rgb([0.5; 3], [0.5; 3], BlendMode::Multiply), [0.25; 3]);
```

## 已知限制

- `GpuRecoveryMachine` 只是状态机：设备丢失后 `GpuSurface` 只返回 `DeviceLost`，不重建适配器/设备/管线，`recovery_state()` 会停在 `Lost`；软件降级由 `apex-runtime` 的 `Presenter` 切换 `Backend` 完成。
- 损伤局部重绘在存在 `Primitive::Path`、离屏合成层或透明表面时整体禁用（源码标注为 shortcut，等待部分重绘对齐验证）。
- 无 `TIMESTAMP_QUERY` 的适配器上 `sampled_pass_time` 恒为 `None`；`ShaderEffect::evaluate_cpu_twin` 与 `ShaderToyGraph::evaluate_software` 是确定性占位求值，不是对任意 WGSL 的 CPU 翻译，`validate_wgsl` 只检查入口点关键字与花括号配平。
- `blend_state_for` 对 Overlay / HardLight / SoftLight / Hue / Saturation / Color / Luminosity 退化为普通 premultiplied，精确结果只走离屏 `composite.wgsl` 路径；`PipelineCacheStore` 只校验格式与校验和，不校验实际驱动版本。

## 测试与校验

```sh
cargo test -p apex-render --all-targets
cargo clippy -p apex-render --all-targets -- -D warnings
```

GPU 离屏像素比对测试标记为 `#[ignore]`（需真实适配器）：`cargo test -p apex-render -- --ignored`。
