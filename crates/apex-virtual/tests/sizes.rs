//! Checks virtualized ranges and anchors against known geometry and a linear reference.

use apex_virtual::{Anchor, ColumnLayout, KeyedAnchor, SizeError, SizeTable};

#[test]
fn exact_boundaries_partial_intersections_and_overscan() -> Result<(), SizeError> {
    let sizes = SizeTable::new(100_000, 20.0)?;
    assert_eq!(sizes.offset_of(100_000), Some(2_000_000.0));
    assert_eq!(sizes.offset_of(100_001), None);
    assert_eq!(sizes.visible_range(10_000.0, 40.0, 2), 498..504);
    assert_eq!(sizes.visible_range(10_000.0, 40.00001, 0), 500..503);
    assert_eq!(sizes.visible_range(1_999_999.0, 40.0, 2), 99_997..100_000);
    assert!(sizes.visible_range(2_000_000.0, 40.0, 2).is_empty());
    assert!(sizes.visible_range(-20.0, 20.0, 0).is_empty());
    assert_eq!(sizes.visible_range(-20.0, 20.1, 0), 0..1);
    assert!(sizes.visible_range(0.0, 0.0, usize::MAX).is_empty());
    assert!(sizes.visible_range(f64::NAN, 40.0, 2).is_empty());
    assert!(
        SizeTable::new(0, 5.0)?
            .visible_range(0.0, 20.0, 2)
            .is_empty()
    );
    Ok(())
}

#[test]
fn heights_above_anchor_shift_the_viewport_without_drift() -> Result<(), SizeError> {
    let mut sizes = SizeTable::new(100_000, 35.5)?;
    let saved = Anchor {
        index: 50_000,
        within: 8.0,
    };
    let position = 50_000.0 * 35.5 + 8.0;
    assert_eq!(sizes.offset_for(saved), Some(position));
    assert_eq!(sizes.anchor_at(position), Some(saved));
    assert!(sizes.measure(49_999, 33.0)?);
    assert!(sizes.measure(12, 55.0)?);
    assert!(sizes.measure(99_999, 56.0)?);
    assert!(!sizes.measure(12, 55.0)?);
    assert_eq!(sizes.offset_for(saved), Some(position + 17.0));
    assert_eq!(sizes.anchor_at(position + 17.0), Some(saved));
    assert!(sizes.measure(50_000, 5.0)?);
    assert_eq!(sizes.offset_for(saved), Some(position + 14.0));
    assert!(matches!(
        sizes.measure(99, f64::NAN),
        Err(SizeError::InvalidHeight(_))
    ));
    assert_eq!(
        sizes.measure(sizes.len(), 24.0),
        Err(SizeError::MissingRow(sizes.len()))
    );
    assert!(matches!(
        SizeTable::new(usize::MAX, 16.0),
        Err(SizeError::TooManyRows(_))
    ));
    Ok(())
}

#[test]
fn prefix_index_matches_linear_reference_after_each_replacement() -> Result<(), SizeError> {
    let mut heights = [4.0; 79];
    let mut sizes = SizeTable::new(heights.len(), 4.0)?;
    for round in 0..150 {
        let index = (round * 41 + 9) % heights.len();
        let height = 0.25 + ((round * 73 + 1) % 45) as f64 / 2.0;
        sizes.measure(index, height)?;
        heights[index] = height;
        let mut edge = 0.0;
        let mut visible = Vec::new();
        let offset = (round * 17 % 570) as f64 - 5.0;
        for (index, height) in heights.into_iter().enumerate() {
            assert_eq!(sizes.offset_of(index), Some(edge));
            let bottom = edge + height;
            if bottom > offset && edge < offset + 43.5 {
                visible.push(index);
            }
            edge = bottom;
        }
        assert_eq!(sizes.offset_of(heights.len()), Some(edge));
        assert_eq!(
            sizes.visible_range(offset, 43.5, 0).collect::<Vec<_>>(),
            visible
        );
    }
    Ok(())
}

#[test]
fn keyed_anchor_preserves_viewport_position_across_reordering_and_insertions()
-> Result<(), SizeError> {
    let old_keys = vec!["a", "b", "c", "d", "e"];
    let mut old_sizes = SizeTable::new(old_keys.len(), 20.0)?;
    old_sizes.measure(1, 50.0)?;
    old_sizes.measure(2, 30.0)?;
    // Row "c" starts at 20 + 50 = 70; scroll = 76 means key "c", within = 6.
    let anchor =
        KeyedAnchor::capture(&old_sizes, &old_keys, 76.0).ok_or(SizeError::MissingRow(2))?;
    assert_eq!(*anchor.key(), "c");
    assert_eq!(anchor.within(), 6.0);

    // Prepend two new items and reorder "b" below "c".
    let new_keys = vec!["x", "y", "a", "c", "b", "d", "e"];
    let new_sizes = KeyedAnchor::remap_sizes(&old_sizes, &old_keys, &new_keys, 25.0)
        .ok_or(SizeError::MissingRow(0))?;
    // "x" (25) + "y" (25) + "a" (20) = 70 -> "c" starts at 70, + 6 within = 76.
    let restored = anchor
        .resolve_offset(&new_sizes, &new_keys)
        .ok_or(SizeError::MissingRow(3))?;
    assert_eq!(restored, 76.0);
    Ok(())
}

#[test]
fn column_layout_windows_scrollable_columns_while_keeping_pinned_prefix() -> Result<(), SizeError> {
    let widths = vec![60.0; 500];
    let mut cols = ColumnLayout::new(&widths, 2)?;
    assert_eq!(cols.pinned_count(), 2);
    assert_eq!(cols.pinned_width(), 120.0);
    assert_eq!(cols.total_width(), 30_000.0);

    let first_view = cols.visible_scrollable_range(0.0, 300.0, 1);
    assert_eq!(first_view, 2..6);

    let scrolled_view = cols.visible_scrollable_range(6_000.0, 300.0, 1);
    assert_eq!(scrolled_view.start, 101);
    assert_eq!(scrolled_view.end, 106);

    cols.set_width(0, 100.0)?;
    assert_eq!(cols.pinned_width(), 160.0);
    assert!(cols.max_scroll_x(300.0) > 0.0);
    Ok(())
}
