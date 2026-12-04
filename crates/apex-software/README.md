# apex-software

确定性 CPU 软件光栅渲染后端：与 `apex-render` 共享同一份 `apex-scene::PaintItem` 列表，承担无头测试、黄金图像素验收以及无 GPU / GPU 设备丢失时的无缝降级呈现。

## 模块职责

- **确定性帧缓冲（`Framebuffer`）**：输出紧密排布的行主序 `0x00RRGGBB` 像素缓冲，支持任意正有限 DPI 缩放与窗口尺寸调整。
- **SDF 与位图软件光栅（`raster`）**：实现圆角矩形 SDF 抗锯齿、线性渐变、高斯阴影近似、矩形裁剪以及 RGBA8 颜色位图 / A8 字形遮罩前景色合成。
- **CPU/GPU 一致性基线**：与 `apex-render` 离屏测试在 150% DPI 下逐通道像素容差 ≤ `±3/255`。

## 快速使用

```rust
use apex_core::{Color, PhysicalSize};
use apex_software::Framebuffer;

let mut fb = Framebuffer::default();
let size = PhysicalSize { width: 320, height: 240 };
fb.draw(size, Color::rgb(240, 244, 248), 1.0, &[])?;
assert_eq!(fb.pixels().len(), 320 * 240);
# Ok::<(), apex_software::FramebufferError>(())
```

## 测试验证

```sh
cargo test -p apex-software --all-targets
cargo clippy -p apex-software --all-targets -- -D warnings
```
