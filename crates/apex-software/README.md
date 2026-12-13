# apex-software

确定性 CPU 光栅渲染后端：与 wgpu 后端共享同一份 `apex_scene::PaintItem`，承担无窗口测试、黄金图像素验收与无 GPU/设备丢失时的软件呈现。

## 模块作用

`apex-software` 是 Apex 双后端策略中的确定性地基。上层 `apex-runtime` 的 `HeadlessWindow`、`WindowPresenter` 直接调用 `Framebuffer::draw_damage` / `draw_to` 将场景栅格化到软缓冲并提交；`apex-render`、`apex-components`、`apex-assets` 的测试用它与 GPU 结果做逐像素对照。它只依赖 `apex-core`（`Color`/`PhysicalSize`/`Point`）与 `apex-scene`（图元与 `DamageTracker`），不依赖 `wgpu`、窗口系统或线程池库——并行度用 `std::thread::scope` 实现。

## 已实现功能

- **不透明帧缓冲（`Framebuffer`）**：`0x00RRGGBB` 行主序。`clear(size, color)`、`size`、`pixels`、静态 `pixel_count(size)`（上限 16,777,216 像素）、`fill_checkerboard(size, tile_px, light, dark)`（透明棋盘格）。
- **整帧与局部绘制**：`draw(size, background, scale, items)` 清屏后按画家序绘制；`draw_parallel(..., threads)` 以水平条带分段，结果与单线程逐位一致；`draw_damage(..., &DamageTracker)` 在尺寸/缩放/底色与上帧一致时只重绘脏瓦片，否则回退整帧；`draw_to(pixels, ...)` / `draw_to_with_threads(..., threads)` 直接写入调用方原生缓冲（缩放/尺寸/长度非法时不触碰 `pixels`）。
- **透明表面**：`draw_transparent(size, scale, items) -> Vec<u8>` 输出预乘 RGBA8（`width*height*4`，初始全透明），供无边框/异形窗口与离屏导出。
- **SDF 圆角矩形**：`Quad` 的 `radius` / `feather` / `stroke` 由解析距离场计算覆盖率；完全不透明且无描边/羽化/渐变时走 `opaque_span` 快速路径整段填充，边缘仍做标量覆盖率混合。
- **渐变**：`Fill::Solid`（线性光预乘）、`Fill::Vertical`（线性光插值）、`Fill::VerticalSrgb`（编码 sRGB 插值）、`Fill::LinearSrgb`（任意角度多停靠点，线性化后混合）。
- **阴影**：`ShadowQuad` 外阴影与 `inset` 内阴影，支持逐角半径、spread、offset、blur（smoothstep 解析衰减）；`is_inset` 使用盒内覆盖率与 spread 位移组合。
- **位图**：`ImageQuad` 支持 `BitmapFormat::Rgba8Srgb` 与 `Mask8`，按目标像素反算源纹素（`image_texel`，1:1 尺寸保持整数边界），应用 `tint` 与裁剪。
- **矢量路径**：`PathPrim::contains`（奇偶规则填充 + 描边半宽距离）逐像素判定，支持裁剪与图层不透明度。
- **混合模式**：`BlendMode` 全部 16 种；可分离模式逐通道计算，Hue/Saturation/Color/Luminosity 使用 `set_lum`/`set_sat` 非可分离公式。普通混合在线性光空间累加后用 4096 级编码表 `encode_byte` 回到 sRGB，保证每个字节边界与 `encode_reference` 完全一致。
- **backdrop 模糊**：`LayerSpec::backdrop_blur > 0` 时对图元包围盒执行水平+垂直两遍一维盒式模糊，物理半径 `clamp(1, 16)`。
- **软件材质（`material`）**：`MaterialKind::{Mica, MicaAlt, Acrylic, Glass, Smoke}`、`MaterialSurfaceParams::{new, with_tint, with_focused, with_tint_opacity, kind}`、`render_material_backdrop(size, params) -> Vec<u32>`；基于低频正弦色场 + 预生成 96×96 哈希噪声，不截屏、无随机数、跨帧逐像素确定。
- **文本伽马**：`text_gamma_lut(alpha) -> f32` 提供 γ≈1.43 的感知覆盖率查表（`TEXT_GAMMA_LUT`）。
- **并行调度**：`NATIVE_WORKERS` 取 `available_parallelism().min(12)`；区域 ≥512×1024 像素且行数 ≥ workers×8 才启用多线程，`draw_parallel` / `draw_to_with_threads` 的线程数钳制在 `1..=16`。

## 实现原理

普通混合路径在预乘线性光空间进行：像素字节先经 256 项 `DECODE` 表转线性，混合后再经 `ENCODE`（4096 段斜坡 + 每字节精确 f32 阈值）转回 sRGB，因此同一输入在不同线程数、不同运行次数下逐位相同（完全不透明的实色快路径直接写入打包 sRGB）。像素范围由 `aa = 0.5 / scale` 外扩 1 个物理像素，避免抗锯齿边缘被裁剪。

```mermaid
flowchart TB
  P[PaintItem 列表] --> L{LayerSpec?}
  L -- backdrop_blur>0 --> BL[apply_box_blur 两遍一维]
  L --> O{图元类型}
  O --> Q[Quad: SDF 覆盖率 + opaque_span 快路径]
  O --> S[Shadow: smoothstep 外/内阴影]
  O --> I[Image: 纹素采样 + tint]
  O --> PA[Path: contains 布尔命中]
  O --> CB[Callback: run_software]
  Q --> B[blend / blend_with_mode]
  S --> B
  I --> B
  PA --> B
  B --> E[encode_byte → 0x00RRGGBB]
```

覆盖率与描边的解析式（真实源码）：

```rust
// crates/apex-software/src/raster.rs
fn quad_coverage(quad: &apex_scene::Quad, p: [f32; 2], [w, h]: [f32; 2], aa: f32) -> f32 {
    let x = (p[0] - w).abs() - w;
    let y = (p[1] - h).abs() - h;
    let radius = quad.radius();
    let feather = quad.feather();
    let qx = x + radius;
    let qy = y + radius;
    let distance = box_distance(qx, qy) - radius;
    let coverage = ((aa + feather - distance) / (2.0 * aa + feather)).clamp(0.0, 1.0);
    // ...内描边：从外覆盖率中减去内部距离场覆盖率
}
```

并行画带时先用 scoped thread 分摊行带；若线程创建失败，已启动线程先 join，再对整段做单线程重绘（`paint_region` 尾部逻辑）。`can_split_bands` 在存在 `Callback` 或任何 `backdrop_blur` 图元时禁用切分，因为回调需要整帧、模糊需要相邻行。

## 使用方式

```rust
use apex_core::{Color, PhysicalSize, Rect};
use apex_scene::{Fill, Node, Quad, Scene};
use apex_software::{Framebuffer, MaterialKind, MaterialSurfaceParams, render_material_backdrop};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let rect = Rect::from_xywh(8.0, 8.0, 64.0, 32.0).ok_or("rect")?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(rect, Fill::Solid(Color::rgb(96, 160, 255).into()))
                .rounded(8.0)
                .into(),
        )),
    )?;

    // 1. 整帧绘制到 1.5x 缩放的 160x120 缓冲。
    let size = PhysicalSize::new(160, 120);
    let mut fb = Framebuffer::default();
    fb.draw(size, Color::rgb(18, 22, 30), 1.5, &scene.paint_items())?;
    assert_eq!(fb.pixels().len(), 160 * 120);

    // 2. 局部脏区重绘：尺寸/缩放/底色与上帧一致时只重画脏瓦片。
    let mut damage = apex_scene::DamageTracker::default();
    damage.record_change(Some(rect), None, 0.0);
    fb.draw_damage(size, Color::rgb(18, 22, 30), 1.5, &scene.paint_items(), &damage)?;

    // 3. 透明离屏导出（预乘 RGBA8）。
    let rgba = fb.draw_transparent(size, 1.5, &scene.paint_items())?;
    assert_eq!(rgba.len(), 160 * 120 * 4);

    // 4. 直接写入调用方的 0x00RRGGBB 缓冲。
    let mut native = vec![0u32; 160 * 120];
    Framebuffer::draw_to(&mut native, size, Color::default(), 1.0, &scene.paint_items(), None)?;

    // 5. 确定性材质背景：同一参数两次结果逐像素一致。
    let params = MaterialSurfaceParams::new(MaterialKind::Mica)
        .with_tint(Color::rgb(240, 244, 250))
        .with_focused(true);
    let a = render_material_backdrop(PhysicalSize::new(64, 48), params);
    let b = render_material_backdrop(PhysicalSize::new(64, 48), params);
    assert_eq!(a, b);
    let _gamma = apex_software::text_gamma_lut(128);
    Ok(())
}
```

已知限制（源码注释明示）：`PathPrim` 在软件后端使用逐像素布尔命中（`contains`），笔画边界没有解析抗锯齿；`Fill` 仅支持线性类渐变，无径向/锥形渐变与图案；backdrop blur 是两遍盒式模糊（近似高斯）；`CallbackPrimitive` 在透明 RGBA8 通道不执行，需回到不透明缓冲；`draw_to` 要求 `damage` 覆盖自上次渲染以来的全部变更，否则需传 `None` 全量重绘；`FramebufferError` 在像素数超过 16,777,216 或 `scale` 非正/非有限时拒绝。

## 测试与校验

```sh
cargo test -p apex-software --all-targets
cargo clippy -p apex-software --all-targets -- -D warnings
```
