//! Pinned-column budgets, clipping and atomic width changes.

use apex::r#virtual::{ColumnLayout, SizeError};

#[test]
fn viewport_edges_and_width_updates_preserve_pinned_prefix() -> Result<(), SizeError> {
    let mut columns = ColumnLayout::new(&[10.0, 20.0, 30.0, 40.0], 1)?;
    assert_eq!(columns.len(), 4);
    assert!(!columns.is_empty());
    assert_eq!(columns.offset_of(2), Some(30.0));
    assert_eq!(columns.offset_of(5), None);
    assert_eq!(columns.scrollable_width(), 90.0);
    for viewport in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
        assert_eq!(columns.max_scroll_x(viewport), 0.0);
        assert_eq!(columns.visible_scrollable_range(0.0, viewport, 1), 1..1);
    }
    assert_eq!(columns.visible_scrollable_range(0.0, 5.0, 1), 1..1);
    assert_eq!(columns.visible_scrollable_range(-100.0, 30.0, 0), 1..2);
    assert_eq!(columns.visible_scrollable_range(1000.0, 30.0, 0), 3..4);
    assert_eq!(
        columns.visible_scrollable_range(0.0, 30.0, usize::MAX),
        1..4
    );
    assert!(!columns.set_width(1, 20.0)?);
    assert!(matches!(
        columns.set_width(1, 0.0),
        Err(SizeError::InvalidHeight(_))
    ));
    assert_eq!(columns.total_width(), 100.0);
    assert!(columns.set_width(0, 15.0)?);
    assert_eq!(columns.pinned_width(), 15.0);
    assert_eq!(columns.total_width(), 105.0);
    Ok(())
}
