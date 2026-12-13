# apex-virtual

渲染器无关的虚拟化算术内核：树状数组行高索引、按键保锚、水平列窗口、二维动态网格与按块实测高度延续。

## 模块作用

- **定位**：只做“第几项在哪个像素、哪个像素落进哪个窗口”的纯算术，不持有组件、不渲染、不感知平台。`apex-editor` 的 `EditorViewport` 与 `apex-components` 的虚拟列表直接复用本 crate。
- **依赖**：`apex-macros`（`Anchor` 的 Getter/Setter 派生）与 `thiserror`（`SizeError`）；无第三方运行时依赖。
- **边界**：不负责节点回收/挂载，也不缓存内容；`MeasuredBlocks` 只保存哈希与高度，内容由调用方按索引取用。

## 已实现功能

### 一维尺寸索引（`size_table.rs`）

- `SizeTable::new(count, estimate)`：以 1/256 逻辑像素为单位的 `u32` 高度数组 + `u64` 树状数组；行数上限 `MAX_ROWS = 10_000_000`，高度有效域 `1/256..=1_000_000.0`，分配失败返回 `SizeError::Allocation`。
- `len`、`is_empty`、`measure(index, height) -> Result<bool, SizeError>`（值未变返回 `false`）、`offset_of(index)`（`index == len()` 返回总高度）、`visible_range(offset, viewport, overscan) -> Range<usize>`、`anchor_at(offset) -> Option<Anchor>`、`offset_for(anchor) -> Option<f64>`。
- `Anchor { index, within }` 记录视口领先行与行内像素偏移；`offset_for` 会把 `within` 钳制到该行当前高度，行变矮时不跳位。
- `SizeError::{TooManyRows, InvalidHeight, MissingRow, Allocation}`；高度非法时不改动表。

### 按键保锚（`keyed_anchor.rs`）

- `KeyedAnchor<K>`：`capture(sizes, keys, scroll_offset)` 记录领先业务键与 `within`；`key`、`within` 读取；`resolve_offset(new_sizes, new_keys)` 在重排/插入/删除后按键重新定位，键消失时退回 `fallback_index` 并钳制。
- `KeyedAnchor::remap_sizes(old_sizes, old_keys, new_keys, default_estimate)` 按键搬迁已实测高度，新键使用估计值；旧表不可用时返回 `None`。

### 水平列窗口（`column_layout.rs`）

- `ColumnLayout::new(widths, pinned_count)` 内部复用 `SizeTable`；`pinned_count > widths.len()` 返回 `MissingRow`。
- `len`、`is_empty`、`pinned_count`、`pinned_width`、`total_width`、`scrollable_width`、`max_scroll_x(viewport_width)`、`offset_of(index)`、`set_width(index, width)`。
- `visible_scrollable_range(scroll_x, viewport_width, overscan)` 先扣除固定列宽度，再把水平偏移映射到可滚动列区间，结果严格 `>= pinned_count`。

### 二维动态网格（`dynamic_grid.rs`）

- `DynamicSizeGrid::new(row_count, col_count, row_estimate, col_estimate)`：行、列各一条 `SizeTable` 轴。
- `row_count`、`col_count`、`measure_row`、`measure_col`、`total_height`、`total_width`、`cell_rect(row, col) -> Option<[x, y, w, h]>`。
- `anchor_at(scroll_x, scroll_y) -> Option<GridAnchor>` 与 `offset_for(anchor) -> Option<(f64, f64)>`：双轴锚定，测量视口外单元后滚动位置不漂移。
- `visible_window(...) -> DynamicGridWindow` 提供 `rows`、`cols`、`offset_x`、`offset_y`、`total_width`、`total_height`、`cell_count`（挂载单元数）。
- `VirtualDropdownWindow::{new, viewport_height, total_height, visible_range, scroll_into_view}`：`viewport_height` 受 `max_visible_items` 封顶，`visible_range` 固定 2 行 overscan。

### 实测高度延续（`measured.rs`）

- `ExtentStrategy::{Fixed(f32), MeasuredPrefix, AssumeFirst(f32)}` 与 `VirtualExtent::{new, observe_first_measured, set_item_height, total_height, offset_of, visible_range}`。
- `MeasuredBlocks::{new, sync_hashes, carry_measured, record_measured, height_of, offset_of, compensate_scroll_for_anchor}`：公共前缀 + 公共后缀继承实测高度，仅改动块回落估计值。
- 所有高度入口经 `sanitize_height` 过滤 NaN/非正值。

## 实现原理

`SizeTable` 用树状数组保存“以行高为单位”的前缀和。高度先量化为 `u32`（×256），因此测量、前缀与可见区间都是整数运算，避免浮点累计误差。`measure` 只从 `index + 1` 起沿 `lowbit` 向上更新受影响桶：

```mermaid
flowchart LR
    subgraph FT["Fenwick sums（1-based）"]
        S1["sums[1] = h0"]
        S2["sums[2] = h0+h1"]
        S3["sums[3] = h2"]
        S4["sums[4] = h0..h3"]
    end
    M["measure(i, h)"] -->|"i+1 起每次 += lowbit 更新"| FT
    P["offset_of(i)"] -->|"i 起每次 -= lowbit 累加"| FT
    V["visible_range"] -->|"seek() 二进制提升定位首行"| FT
```

```rust
// crates/apex-virtual/src/size_table.rs —— measure() 内部：量化后只更新受影响桶
let old = std::mem::replace(self.heights.get_mut(index)?, height);
let mut bucket = index + 1;
while let Some(sum) = self.sums.get_mut(bucket) {
    *sum = *sum - u64::from(old) + u64::from(height);
    bucket += lowbit(bucket);
}
```

`visible_range` 的语义是“与半开视口相交的行”，overscan 在两侧扩展但裁剪到 `0..len`；非有限偏移、零高度视口、空表均返回 `0..0`。`seek` 从最高二次幂步长向下试探，`candidate` 越界时 `sums.get(candidate)` 返回 `None` 自然终止，复杂度 O(log n)。

`MeasuredBlocks` 解决“增量重解析后高度丢失导致闪跳”：`carry_measured` 对旧哈希与新哈希做两轮游标比较——前缀 `prefix` 从 0 递增、后缀 `suffix` 从尾部递增，两端命中的块原样继承 `self.heights[...]`，中间未命中的条目保持 `None`，读取时由 `height_of` 回落到 `estimated_height`。因此“编辑中间段落”只会重置该段高度，上方与下方块都不闪跳。

## 使用方式

```rust
use apex_virtual::{
    ColumnLayout, DynamicSizeGrid, ExtentStrategy, KeyedAnchor, MeasuredBlocks, SizeError,
    SizeTable, VirtualDropdownWindow, VirtualExtent,
};

fn main() -> Result<(), SizeError> {
    // 1. 10 万行、24px 估计高度的树状数组索引（文档测试同款场景）
    let mut sizes = SizeTable::new(100_000, 24.0)?;
    let anchor = sizes.anchor_at(72_008.0).ok_or(SizeError::MissingRow(3000))?;
    sizes.measure(5, 64.0)?;
    let scroll = sizes.offset_for(anchor).ok_or(SizeError::MissingRow(*anchor.index()))?;
    assert_eq!(scroll, 72_048.0);
    assert_eq!(sizes.visible_range(scroll, 40.0, 1), 2999..3003);

    // 2. 头部插入一行后按键恢复滚动位置
    let old_keys: Vec<u64> = (0..100_000).collect();
    let keyed = KeyedAnchor::capture(&sizes, &old_keys, scroll).ok_or(SizeError::MissingRow(1))?;
    let mut new_keys = vec![999_999u64];
    new_keys.extend_from_slice(&old_keys);
    let remapped = KeyedAnchor::remap_sizes(&sizes, &old_keys, &new_keys, 24.0)
        .ok_or(SizeError::MissingRow(2))?;
    assert!(keyed.resolve_offset(&remapped, &new_keys).is_some());

    // 3. 固定前 2 列 + 水平窗口
    let cols = ColumnLayout::new(&[80.0; 1_000], 2)?;
    assert!(cols.visible_scrollable_range(400.0, 500.0, 2).start >= 2);

    // 4. 二维网格、虚拟下拉与三种 extent 策略
    let mut grid = DynamicSizeGrid::new(500, 100, 30.0, 80.0)?;
    grid.measure_row(2, 90.0)?;
    let (x, y) = grid.anchor_at(820.0, 910.0).map_or((0.0, 0.0), |a| {
        grid.offset_for(a).unwrap_or((0.0, 0.0))
    });
    assert!(grid.visible_window(x, y, 320.0, 180.0, 1, 1).cell_count() > 0);
    assert_eq!(VirtualDropdownWindow::new(10_000, 28.0, 8).viewport_height(), 224.0);
    let fixed = VirtualExtent::new(1_000_000, ExtentStrategy::Fixed(24.0));
    assert_eq!(fixed.total_height(), 24_000_000.0);

    // 5. 按块实测延续
    let mut blocks = MeasuredBlocks::new(40.0);
    blocks.sync_hashes(&[101, 102, 103]);
    blocks.record_measured(0, 60.0);
    blocks.carry_measured(&[101, 999, 103]);
    assert_eq!((blocks.height_of(0), blocks.height_of(1)), (60.0, 40.0));
    Ok(())
}
```

## 测试与校验

```sh
cargo test -p apex-virtual --all-targets
cargo clippy -p apex-virtual --all-targets -- -D warnings
```

`tests/sizes.rs` 用线性参考模型逐轮校验前缀和；`tests/anchor_boundaries.rs` 覆盖边界与漂移；`tests/column_layout.rs`、`tests/keyed_anchor.rs`、`tests/measured_blocks.rs`、`tests/v4_dynamic_grid.rs` 覆盖列窗口、重排保锚、高度延续与二维网格；`src/size_table.rs` 另含一个文档测试。

## 已知边界

- `VirtualExtent` 在 `MeasuredPrefix` 下的 `offset_of` 是 O(index) 线性求和，不是树状数组；百万项且频繁随机定位时应改用 `SizeTable`。
- `MeasuredBlocks` 只按哈希判断块是否变化，碰撞会错误沿用旧高度；`carry_measured` 不做中间块重排对齐。
- `ExtentStrategy::AssumeFirst` 只用首个实测值线性外推，不感知后续真实高度差异。
- `ColumnLayout::visible_scrollable_range` 假设固定列始终占据 `pinned_width`，未支持固定列吸顶折叠或列隐藏。
- `SizeTable` 行高精度固定为 1/256 像素，小于该量级的差异会被舍入为不变。
