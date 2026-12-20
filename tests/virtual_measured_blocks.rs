//! Tests for ZMark-style MeasuredBlocks same-frame measurement with prefix/suffix height carryover
//! and Floem-style 3-tier ExtentStrategy virtual stack arithmetic.

use apex::r#virtual::{ExtentStrategy, MeasuredBlocks, VirtualExtent};

#[test]
fn measured_blocks_preserves_top_block_and_carries_heights_across_reparse() {
    let mut blocks = MeasuredBlocks::new(40.0);
    blocks.sync_hashes(&[101, 102, 103, 104, 105]);
    blocks.record_measured(0, 60.0);
    blocks.record_measured(1, 90.0);
    blocks.record_measured(4, 120.0);
    assert_eq!(blocks.height_of(0), 60.0);
    assert_eq!(blocks.height_of(1), 90.0);
    assert_eq!(blocks.height_of(4), 120.0);

    // 修改中间块 2，前后缀未变块（0, 1 与尾部 105）应通过 carry_measured 继承实测高度不闪跳。
    blocks.carry_measured(&[101, 102, 999, 104, 105]);
    assert_eq!(blocks.height_of(0), 60.0);
    assert_eq!(blocks.height_of(1), 90.0);
    assert_eq!(blocks.height_of(2), 40.0);
    assert_eq!(blocks.height_of(4), 120.0);

    // 锚定视口顶块 3 并在上方高度变化时补偿滚动偏移，保持顶块视觉不动。
    let old_offset = blocks.offset_of(3);
    blocks.record_measured(2, 100.0);
    let adjusted_scroll = blocks.compensate_scroll_for_anchor(old_offset, 3, 0.0);
    assert!((adjusted_scroll - blocks.offset_of(3)).abs() < 0.01);
}

#[test]
fn three_tier_extent_strategy_supports_fixed_measured_and_assume_first_at_million_rows() {
    let fixed = VirtualExtent::new(1_000_000, ExtentStrategy::Fixed(24.0));
    assert_eq!(fixed.total_height(), 24_000_000.0);
    let range = fixed.visible_range(240_000.0, 480.0, 2);
    assert!(range.len() <= 25);

    let mut assume = VirtualExtent::new(100_000, ExtentStrategy::AssumeFirst(30.0));
    assume.observe_first_measured(48.0);
    assert_eq!(assume.total_height(), 4_800_000.0);

    let mut variable = VirtualExtent::new(5, ExtentStrategy::MeasuredPrefix);
    variable.set_item_height(0, 20.0);
    variable.set_item_height(1, 50.0);
    variable.set_item_height(2, 30.0);
    assert_eq!(variable.offset_of(2), 70.0);
}
