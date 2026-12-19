//! Deletion fallback, clamping, and empty/mismatched sources for virtual anchors.

use apex::r#virtual::{Anchor, ColumnLayout, KeyedAnchor, SizeError, SizeTable};

#[test]
fn deleted_key_falls_back_and_shrinking_rows_clamp_within_offset()
-> Result<(), Box<dyn std::error::Error>> {
    let old = SizeTable::new(3, 20.0)?;
    let anchor = KeyedAnchor::capture(&old, &["a", "b", "c"], 57.0).ok_or("anchor")?;
    let small = SizeTable::new(2, 5.0)?;
    assert_eq!(anchor.resolve_offset(&small, &["a", "b"]), Some(10.0));
    assert_eq!(anchor.resolve_offset(&small, &[]), Some(0.0));
    assert_eq!(anchor.resolve_offset(&small, &["a", "b", "c"]), None);
    assert_eq!(KeyedAnchor::capture(&old, &["a"], 57.0), None);
    assert_eq!(old.anchor_at(-100.0), Some(Anchor::with_all(0, 0.0)));
    assert_eq!(old.anchor_at(100.0), Some(Anchor::with_all(2, 20.0)));
    assert_eq!(old.anchor_at(f64::INFINITY), None);
    assert_eq!(old.offset_for(Anchor::with_all(1, -2.0)), Some(20.0));
    assert_eq!(old.offset_for(Anchor::with_all(1, f64::NAN)), None);
    let remapped =
        KeyedAnchor::remap_sizes(&small, &["a", "b", "c"], &["c", "a"], 17.0).ok_or("sizes")?;
    assert_eq!(remapped.offset_of(2), Some(22.0));
    assert!(KeyedAnchor::remap_sizes(&small, &["a"], &["a"], 0.0).is_none());
    Ok(())
}

#[test]
fn invalid_widths_and_all_pinned_columns_cannot_create_scrollable_content() -> Result<(), SizeError>
{
    assert!(matches!(
        ColumnLayout::new(&[10.0, 0.0], 0),
        Err(SizeError::InvalidHeight(_))
    ));
    assert!(matches!(
        ColumnLayout::new(&[], 10),
        Err(SizeError::MissingRow(10))
    ));
    let empty = ColumnLayout::new(&[], 0)?;
    assert!(empty.is_empty());
    let mut pinned = ColumnLayout::new(&[10.0, 12.0], 2)?;
    assert_eq!(pinned.pinned_count(), 2);
    assert_eq!(pinned.max_scroll_x(5.0), 0.0);
    assert!(
        pinned
            .visible_scrollable_range(0.0, 5.0, usize::MAX)
            .is_empty()
    );
    assert!(matches!(
        pinned.set_width(2, 14.0),
        Err(SizeError::MissingRow(2))
    ));
    assert_eq!(pinned.total_width(), 22.0);
    Ok(())
}
