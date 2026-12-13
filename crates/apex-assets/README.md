# apex-assets

受限的静态/动图解码、后台解码线程、路径与内存预算安全策略，以及 PDF/媒体查看器状态模型。

## 模块作用

`apex-assets` 是 Apex 的资源加载边界层：把不可信的磁盘/网络字节转成 `apex_scene::Bitmap` 或 `AnimatedBitmap`，供 `apex-scene` 的 `ImageQuad` 与两个渲染后端消费。它只做解码与策略校验，不做纹理上传。依赖 `apex-core`、`apex-scene`、`image`（启用 `gif`/`ico`/`jpeg`/`png`/`webp`）、`thiserror`；dev 依赖 `apex-software` 用于像素级验证。当前工作区把它声明在 `workspace.dependencies` 中，但尚无其他 crate 的 `src` 直接依赖，消费方目前是自身集成测试。

## 已实现功能

- **静态解码（`decode_bitmap`）**：基于 `image::guess_format` + `ImageReader` 支持 PNG、JPEG、WebP、GIF、ICO，统一输出 `BitmapFormat::Rgba8Srgb`；非 sRGB 的 CICP 色彩空间会通过 `apply_color_space(Cicp::SRGB, ...)` 转换。
- **动图解码（`decode_animated`）**：GIF 与动画 WebP 逐帧合成并携带每帧延迟，输出 `AnimatedBitmap`；PNG/JPEG/ICO 静态输入包装为单帧序列。零延迟帧回退为 100ms（浏览器惯例）。
- **确定性时间轴（`AnimatedBitmap`）**：`from_frames` / `static_frame` / `frames` / `frame_count` / `is_animated` / `total_duration` / `loop_count` / `frame_at(elapsed)`；有限循环播完后停留在最后一帧，无限循环按总时长取模。
- **后台解码（`AsyncImageDecoder`）**：单工作线程 + 有界输入/输出 `sync_channel`（容量参数），`submit(Vec<u8>)` 返回 `(DecodeRequestId, DecodeTicket)`；`DecodeTicket::cancel` 为协作取消（发布前/后各检查一次）；`poll_ready()` 非阻塞排空已完成结果；`Drop` 先关闭通道再 `join` 工作线程。
- **安全策略（`AssetScope`）**：`validate_relative_path` 拒绝绝对路径、`..`、根/前缀组件，规范化后校验扩展名白名单（默认 `png/jpg/jpeg/webp/gif/ico/svg`）；`with_allowed_extensions` 去点并转小写；`validate_encoded_size`（默认 20 MiB）与 `validate_decoded_dimensions`（默认 400 万像素）。
- **预算缓存（`AssetBudgetCache`）**：按字节记账的 LRU，`insert(key, bytes)` 返回被驱逐键列表，`touch` 提升使用序，`used_bytes` / `budget_bytes`（默认 48 MiB）。
- **PDF 查看模型（`PdfViewModel`）**：`new(page_count, max_cached_pages)`、`set_zoom`（0.25..=8.0）、`cache_rendered_page` 有界 LRU 页面栅格记录、`cached_page_count`、`register_page_text`（`PdfPageTextSpan`）、`text_at(page, point)` 文本层命中、`search_text(needle)` 返回升序页号、`set_active_page`。
- **媒体查看模型（`MediaViewModel`）**：`play` / `pause` / `seek_ms`（钳制到 `0..=duration_ms`，到达末尾置 `MediaPlaybackState::Ended`）/ `set_volume`（0..=1）/ `set_fullscreen`；`MediaPlaybackState::{Paused,Playing,Ended}`。

## 实现原理

解码预算是多层的：先检查编码长度上限（32 MiB），再让 `image` 的 `Limits` 限制单轴 ≤4096 与最大分配；动图另设 256 帧与 128 MiB 解码字节总量上限，超限统一返回 `DecodeError::AnimationBudget`。`DecodeError` 同时覆盖编码超长、格式不识别、动画预算、线程池忙、codec 错误与 `BitmapError` 转换。

```mermaid
flowchart LR
  B[原始字节] --> L{≤32MiB?}
  L -- 否 --> E1[EncodedLength]
  L -- 是 --> G[guess_format]
  G --> S{静态?}
  S -- PNG/JPEG/ICO --> D[decode_bitmap → Bitmap RGBA8]
  S -- GIF/WebP --> A{GIF 或 has_animation?}
  A -- 否 --> D
  A -- 是 --> F[逐帧收集 + 延迟/预算]
  F --> M[AnimatedBitmap]
  M --> Bm[Bitmap 每帧]
  D --> Q[apex_scene::ImageQuad]
```

工作线程的协作取消语义：

```rust
// crates/apex-assets/src/loader.rs
while let Ok(job) = job_rx.recv() {
    if job.cancelled.load(Ordering::Acquire) {
        continue;
    }
    let result = decode_animated(&job.bytes);
    if job.cancelled.load(Ordering::Acquire) {
        continue;
    }
    if done_tx.send(DecodedAsset { id: job.id, result }).is_err() {
        break;
    }
}
```

安全路径规范化的核心是只接受 `Component::Normal`，其余组件（`..`/根/盘符）一律 `PathTraversal`；解析结果再 `root.join(normalized)` 拼成最终绝对路径。`PdfViewModel` 的页面缓存使用 `HashMap<usize, usize>` + `VecDeque` 的"懒 LRU"：命中已擦除重排，未命中超限则弹出队首。

## 使用方式

```rust
use std::path::Path;
use std::time::Duration;

use apex_assets::{
    AnimatedBitmap, AssetBudgetCache, AssetScope, AsyncImageDecoder,
    MediaPlaybackState, MediaViewModel, PdfPageTextSpan, PdfViewModel, decode_bitmap,
    decode_animated,
};
use apex_core::{Point, Rect};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. 静态解码并校验像素预算。
    let scope = AssetScope::new(Path::new("docs"))
        .with_max_file_bytes(8 * 1024 * 1024)
        .with_max_decoded_pixels(1_000_000);
    let path = scope.validate_relative_path(Path::new("images/diagram.png"))?;
    let encoded = std::fs::read(path)?;
    scope.validate_encoded_size(encoded.len())?;
    let bitmap = decode_bitmap(&encoded)?;
    scope.validate_decoded_dimensions(bitmap.size())?;

    // 2. 动图：逐帧采样。
    let animated: AnimatedBitmap = decode_animated(&encoded)?;
    if let Some(frame) = animated.frame_at(Duration::from_millis(120)) {
        let _ = (frame.bitmap(), frame.delay());
    }

    // 3. 后台解码（有界队列，可取消）。
    let decoder = AsyncImageDecoder::new(4)?;
    let (_id, ticket) = decoder.submit(encoded.clone())?;
    let _ = ticket.is_cancelled();
    for done in decoder.poll_ready() {
        let _ = done.into_result();
    }

    // 4. PDF 页面缓存 + 文本层命中；媒体播放状态。
    let mut pdf = PdfViewModel::new(120, 8);
    let span = Rect::from_xywh(10.0, 20.0, 160.0, 18.0).ok_or("span")?;
    pdf.register_page_text(3, vec![PdfPageTextSpan::new(span, "Apex")]);
    pdf.cache_rendered_page(3, 1024);
    let _ = pdf.text_at(3, Point::new(20.0, 26.0));
    let _ = pdf.search_text("Apex");

    let mut media = MediaViewModel::new(90_000);
    media.play();
    media.seek_ms(30_000);
    assert_eq!(media.state(), MediaPlaybackState::Playing);

    let mut budget = AssetBudgetCache::default();
    let evicted = budget.insert("diagram", 1024 * 512);
    let _ = (evicted, budget.used_bytes(), pdf.cached_page_count());
    Ok(())
}
```

已知限制（源码注释明示）：静态解码只产出 poster 帧；受支持的是 CICP 色彩空间映射，EXIF 方向与 ICC 配置文件尚未应用；`AssetScope` 的扩展名白名单含 `svg`，但 `decode_bitmap` 并不解码 SVG；PDF 模型只保存页面栅格字节数与文本层，不做实际 PDF 解析或光栅化。

## 测试与校验

```sh
cargo test -p apex-assets --all-targets
cargo clippy -p apex-assets --all-targets -- -D warnings
```
