# apex-virtual

渲染器无关的高性能虚拟化尺寸索引、按键保锚与水平列窗口计算内核。

## 模块职责

- **`SizeTable`**：基于树状数组（Fenwick Tree）以 1/256 逻辑像素精度存储高达 1000 万行的估计/实测行高；单行高度更新、前缀偏移计算和可见区间查询均为 $O(\log n)$。
- **`Anchor` / `KeyedAnchor<K>`**：视口领先行及行内像素偏移的滚动锚点。`KeyedAnchor` 支持在数据源重排、头部插入或删除行后，按稳定业务键 `K` 自动重映射实测行高并恢复无跳动滚动位置。
- **`ColumnLayout`**：支持变宽列、左侧固定列（`pinned_count`）与水平滚动列窗口计算 `visible_scrollable_range`，单列调宽同样为 $O(\log n)$。

## 快速使用

```rust
use apex_virtual::{ColumnLayout, KeyedAnchor, SizeTable};

fn main() -> Result<(), apex_virtual::SizeError> {
    // 1. 10 万行动态行高索引 + 重排后按键保锚
    let old_keys: Vec<u64> = (0..100_000).collect();
    let mut sizes = SizeTable::new(old_keys.len(), 24.0)?;
    sizes.measure(5, 64.0)?;
    let anchor = KeyedAnchor::capture(&sizes, &old_keys, 72_008.0).expect("anchor");

    let mut new_keys = vec![999_999u64]; // 头部插入新记录
    new_keys.extend_from_slice(&old_keys);
    let new_sizes = KeyedAnchor::remap_sizes(&sizes, &old_keys, &new_keys, 24.0).expect("remap");
    let restored_offset = anchor.resolve_offset(&new_sizes, &new_keys).expect("offset");
    assert!((restored_offset - 72_032.0).abs() < 0.01);

    // 2. 固定前 2 列 + 水平窗口化
    let widths = vec![80.0; 1_000];
    let cols = ColumnLayout::new(&widths, 2)?;
    let visible = cols.visible_scrollable_range(400.0, 500.0, 2);
    assert!(visible.start >= 2);
    Ok(())
}
```

## 实际效果

- 10 万行数据初始化、实测更新、可见区间查询微秒级完成，避免全量线性累加。
- 重排或头部插入记录时，视口领先行与行内位置严格保持稳定，不发生视觉跳变。
- 1000 列数据表格配合 `ColumnLayout` 可在任意水平滚动位置仅构建视口可见列与左侧固定列。

## 测试验证

```sh
cargo test -p apex-virtual --all-targets
cargo test -p apex-virtual --doc
cargo clippy -p apex-virtual --all-targets -- -D warnings
```
