# apex-assets

面向 Apex 软件与 GPU 双后端的安全受限静态图像资源解码器。

## 模块职责

- **格式自动识别与解码（`decode_bitmap`）**：从原始字节识别并解码 PNG、JPEG、WebP、GIF 与 ICO，输出统一的 `apex_scene::Bitmap`（RGBA8 sRGB 紧密排布），直接供软件光栅器与 wgpu 纹理图集使用。
- **安全边界与防 OOM 限制**：硬性限制单份压缩输入 ≤ 32 MiB、解码后单轴像素 ≤ 4096 px，损坏或超限文件返回结构化 `DecodeError`，绝不 panic 或耗尽内存。

## 快速使用

```rust
use apex_assets::decode_bitmap;

fn load_icon(bytes: &[u8]) -> Result<apex_scene::Bitmap, apex_assets::DecodeError> {
    decode_bitmap(bytes)
}
```

## 实际效果

- 集成测试使用真实 PNG / JPEG / WebP / GIF / ICO 与超尺寸损坏夹具验证透明像素合成、颜色精度与边界拒绝。

## 测试验证

```sh
cargo test -p apex-assets --all-targets
cargo clippy -p apex-assets --all-targets -- -D warnings
```
