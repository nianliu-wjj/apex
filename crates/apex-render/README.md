# apex-render

窗口系统无关的 `wgpu` GPU 合成器：通过实例化 SDF 着色器、区间增量上传、纹理图集缓存与在途帧背压驱动 Metal / D3D12 / Vulkan 呈现。

## 模块职责

- **实例化 SDF 图元管线（`quads.wgsl`）**：单套着色管线覆盖圆角矩形、线性渐变、阴影与位图/字形图集采样；100 张阴影渐变卡片场景仅需 2 次 draw call。
- **区间增量上传与合批**：仅在实例变更区间上传增量字节（例如修改 100 张卡片中的 1 张，上传字节从 16,000 B 降至 80 B；静态帧零上传）。
- **在途帧背压与设备丢失恢复（`FrameGate` / `GpuSurface`）**：最多允许 2 帧在途提交，避免队列堆积；表面过期/丢失时自动重配，设备不可恢复丢失时通知上层降级软件渲染。
- **可选日志埋点（`logging` feature）**：接入 `apex-log` 在设备初始化与丢失时记录结构化诊断事件。

## 快速使用

```sh
# 100 卡片合批与增量上传验证
cargo run -p apex-runtime --example static_cards -- --check-gpu
# 1080p 发布版 GPU 基准测试
cargo run --release -p apex-runtime --example static_cards -- --bench-gpu
# GPU 离屏像素 vs 软件光栅像素容差比对（±3/255）
cargo test -p apex-render -- --ignored
```

## 实际效果

- Windows DX12 / RTX 4060 Laptop 发布版 1080p 100 卡片实测：每帧 2 次 draw call，p50 = 0.165 ms，p99 = 0.692 ms，远低于 3 ms / 8 ms 预算线。

## 测试验证

```sh
cargo test -p apex-render --all-targets --all-features
cargo clippy -p apex-render --all-targets --all-features -- -D warnings
```
