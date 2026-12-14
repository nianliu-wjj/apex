# apex-text

基于 `parley` + `swash` 的文本塑形、双向断行、光标/选区命中与多页字形图集引擎。

## 模块作用

`apex-text` 是 Apex 核心引擎层中唯一的文本事实源，位于 `apex-core` / `apex-scene` 之上、`apex-components` / `apex-inspector` / `apex-runtime` 之下。它负责把 UTF-8 段落转换为与绘制原点、DPI 无关的 `ShapedText`，再按显示缩放把字形光栅化为 `Vec<ImageQuad>` 交给 GPU 或软件后端。依赖 `apex-core`（`Point`/`Rect`/`Rgba`）、`apex-scene`（`Bitmap`/`ImageQuad`）、`parley`、`swash`、`lru`、`thiserror`；不依赖任何窗口或渲染后端。`apex-inspector` 与 `apex-cli` 将其作为普通/开发依赖引用。

## 已实现功能

- **段落塑形与缓存**：`TextSystem` 提供 `shape`、`shape_with_foregrounds`、`shape_uncached`、`shape_for_viewport`。短文本（≤128 字节）进 2048 条 LRU，长文本进 128 条 LRU；`shape_for_viewport(viewport_id, ...)` 为每个窗口建立独立的 128 条分区缓存，避免多窗口交替滚动互相驱逐。
- **字体注册与逻辑别名**：`register_font`、`register_font_with_alias`（返回规范家族名并建立别名表）、`resolve_font_alias`、`family_names`；字体数据上限 64 MiB，注册后自动清空塑形缓存。
- **统一文本样式**：`TextStyle` 支持 `with_family` / `with_size`（0.5..=128）/ `with_weight`（1..=1000）/ `with_tabular_numbers`（OpenType `tnum`）/ `with_italic` / `with_line_height` / `with_centered_lines` / `with_quantized_layout`。
- **逻辑布局查询**：`ShapedText` 提供 `size`、`advance_width`、`first_baseline`、`line_ranges`、`is_rtl`、`caret`、`selection`、`byte_at`、`decoration_rects(TextDecoration)`；字节偏移始终对应原始 UTF-8 段落。
- **字形图集**：`atlas` 模块按 512px 宽页打包 `Mask8` 与 `Rgba8Srgb`（COLR/CBDT emoji）两类字形，最多 32 页、1024 条空白字形记录；`TextSystem::paint` 输出按绘制顺序排列的 `ImageQuad`，`take_atlas_dirty_rects` 暴露增量上传矩形 `AtlasDirtyRect`。
- **4 相位水平亚像素定位**：`set_subpixel_x(true)` 将字形 x 量化到 0 / 0.25 / 0.5 / 0.75 物理像素并在缓存键中记录相位（`GlyphKey.subpixel_x`）。
- **CJK 禁则断行**：`wrap_lines_kinsoku(text, max_width, measure_char)` 实现行首禁则（句读、闭括号等）与行尾禁则（开括号、货币符等），返回带 `text` / `byte_range` / `width` 的 `WrappedLine`。
- **可访问文本拆分**：`split_text(source, SplitGranularity::{Lines,Words,Chars})` 返回 `SplitTextResult`，保留完整 `accessible_label` 并恒将视觉碎片标记为 `aria_hidden_pieces`。
- **富文本行**：`RichTextSpan`（颜色、`TextDecoration`、tabular、链接）与 `RichLineLayout`（`push_span`、`plain_text`、`spans`、`hit_test_link`）。
- **等宽网格度量**：`MonoCellMetrics::from_font_size(font_size, line_height_multiplier)` 给出 `cell_width = max(size*0.6, 1.0)`、`line_height = ceil(size*mult)`、`baseline = round(line_height*0.78)`，`dpi_snapped_baseline(scale)` 对齐设备像素。
- **终端/富格字形键**：`ExtendedGlyphKey::new(codepoint, foreground, background, style_flags)`，自定义 `Hash` 只哈希 codepoint、前景/背景的 `rgb32()` 与标志位。
- **行级缓存**：`LineLayoutCache::new(capacity)` + `get_or_shape(system, line, style, wrap)` 以 HashMap + VecDeque 实现 LRU，暴露 `hits` / `misses`。
- **V5 布局测量缓存**：`MeasurementCache` 以 `MeasureCacheKey(node, content_rev, known_width, known_height, avail_width, avail_height)` 为键（尺寸量化到 1/16 逻辑像素），支持 `invalidate_node`、`hit_rate`；`SegmentedDocumentShaper` 按换行与 2048 字节上限切段，`shape_visible` 只为视口 ± overscan 内的段落塑形。
- **统计**：`TextCacheStats` 暴露 `shape_hits` / `shape_misses` / `glyph_hits` / `glyph_misses` / `atlas_evictions` 五个累计计数器。
- **行内对齐与行数上限**：`TextStyle::with_alignment(LineAlignment::{Start,Center,End,Justify})` 是完整四态；`with_centered_lines` 保留为旧的两态回退。`with_max_rows(n)` 在整形层截断可见行——`ShapedText::size`、`line_ranges`、`decoration_rects` 与图集光栅都遵守该上限，因此 `line-clamp` 不会留下被裁一半的行。
- **字形矢量轮廓**：`ShapedText::glyph_outlines(size_scale)` 用 swash 的 `scale_outline` 导出每个字形的 `OutlineCommand`（MoveTo/LineTo/QuadTo/CurveTo/Close）序列，坐标相对基线原点；`GlyphOutline::to_svg_path(dx, dy)` 直接产出 SVG `d` 属性。颜色字形没有单一轮廓，会被跳过。
- **CJK 标点挤压**：`punctuation::{squeeze_advances, squeeze_positions}` 把连续全角标点（`，。`）、开括号+句读（`「，`）的一侧空白压缩到一半或全部；孤立标点不压缩。`TextStyle::with_punctuation_squeeze` 记录强度并随 `ShapedText` 带出，供布局层计算行内位置。
- **图集脏区的位图关联**：`TextSystem::take_atlas_dirty_regions()` 返回 `(Bitmap, AtlasDirtyRect)`，把页索引解析成目标纹理，供 GPU 宿主直接调用 `upload_atlas_dirty_rects` 做增量上传。

## 实现原理

塑形缓存键 `ShapeKey` 覆盖全部影响布局的输入（文本、前景色区间、字族、字号位模式、字重、tabular、italic、行高、居中、量化布局、换行宽度），因此换色重绘不会触发重新塑形。图集采用按页增长的行式打包：字形先尝试填入已有页的当前行，放不下则换行，页满后再尝试下一页或新建页；页以 `Bitmap` 为键进入 LRU，淘汰时同步移除其字形索引。

```mermaid
flowchart LR
  A[TextStyle + UTF-8] --> B[TextSystem::shape]
  B --> C{ShapeKey 命中?}
  C -- 命中 --> D[Arc&lt;ShapedText&gt;]
  C -- 未命中 --> E[parley ranged_builder]
  E --> F[Layout::break_all_lines]
  F --> D
  D --> G[TextSystem::paint]
  G --> H[swash ScaleContext 光栅化]
  H --> I[Atlas 512px Mask8 / Rgba8Srgb 页]
  I --> J[Vec&lt;ImageQuad&gt; + AtlasDirtyRect]
```

水平亚像素量化保证 `base_x + 相位` 与量化坐标严格一致，避免累积漂移：

```rust
// crates/apex-text/src/atlas.rs
let (aligned_x, subpixel_x) = if subpixel_x_enabled {
    let quantized = (phys_x * 4.0).round() as i64;
    (
        quantized.div_euclid(4) as f64,
        quantized.rem_euclid(4) as u8,
    )
} else {
    (phys_x.round(), 0)
};
```

彩色字形只继承文本透明度（`Rgba::new(white, color.alpha())`），灰度遮罩使用完整前景色着色；`Content::SubpixelMask` 因未实现 LCD 条带渲染而以 `TextError::RasterBudget` 拒绝。`SegmentedDocumentShaper` 针对长文档 128 条 LRU 悬崖，只塑形视口覆盖的段落并在重复查询时直接复用已测尺寸。

## 使用方式

```rust
use apex_core::{Color, Point};
use apex_text::{TextDecoration, TextLineHeight, TextStyle, TextSystem};

fn main() -> Result<(), apex_text::TextError> {
    // 系统字体模式；需要可复现渲染时改用 TextSystem::without_system_fonts + register_font。
    let mut text = TextSystem::new();
    let style = TextStyle::with_all(Some("sans-serif"), 16.0, 400)
        .with_line_height(TextLineHeight::relative(1.5));

    let shaped = text.shape("Apex 支持中英文混排与禁则断行。", style, Some(320.0))?;
    let [width, height] = shaped.size();
    let baseline = shaped.first_baseline().unwrap_or(0.0);
    let caret = shaped.caret(5);
    let hit = shaped.byte_at(Point::new(24.0, 8.0));
    let underline: Vec<_> = shaped.decoration_rects(TextDecoration::Underline).collect();
    assert!(underline.len() <= shaped.line_ranges().count());

    // 1.25 倍物理缩放下光栅化；返回的 ImageQuad 可直接进入 Scene。
    let glyphs = text.paint(
        &shaped,
        Point::new(8.0, 8.0),
        1.25,
        Color::rgb(226, 233, 244).into(),
    )?;
    for rect in text.take_atlas_dirty_rects() {
        let _ = (rect.page_index(), rect.origin(), rect.extent());
    }
    assert!(width > 0.0 && height > 0.0 && baseline > 0.0);
    assert!(caret.is_some() && hit.is_some());
    assert!(!glyphs.is_empty());
    Ok(())
}
```

已知限制（源码注释明示）：单段文本 ≤ `MAX_TEXT_BYTES`（16 KiB）；`paint` 缩放限定 `0.25..=16.0` 且物理字号 > 256px 报 `TextError::RasterScale`；合成倾斜（skew）只作用于矢量轮廓；超过 128 个前景色区间的塑形结果不写入 LRU；目前不产出 LCD 子像素条带位图。

## 测试与校验

```sh
cargo test -p apex-text --all-targets
cargo clippy -p apex-text --all-targets -- -D warnings
```
