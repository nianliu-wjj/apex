//! Quantization, invalid dimensions, and finite anchor restoration.

use apex::r#virtual::{Anchor, SizeError, SizeTable};

#[test]
fn invalid_heights_leave_prefix_sums_unchanged() -> Result<(), SizeError> {
    let mut sizes = SizeTable::new(2, 1.0)?;
    for height in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        0.0,
        1.0 / 512.0,
        1_000_001.0,
    ] {
        assert!(matches!(
            SizeTable::new(1, height),
            Err(SizeError::InvalidHeight(_))
        ));
        assert!(matches!(
            sizes.measure(0, height),
            Err(SizeError::InvalidHeight(_))
        ));
        assert_eq!(sizes.offset_of(2), Some(2.0));
    }
    assert!(!sizes.measure(0, 1.0 + 0.001)?);
    assert!(sizes.measure(0, 1.0 + 0.003)?);
    assert_eq!(sizes.offset_of(1), Some(1.0 + 1.0 / 256.0));
    assert_eq!(sizes.offset_for(Anchor::with_all(3, 0.0)), None);
    assert_eq!(sizes.offset_for(Anchor::with_all(0, f64::INFINITY)), None);
    assert_eq!(SizeTable::new(0, 1.0)?.anchor_at(0.0), None);
    for viewport in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(sizes.visible_range(0.0, viewport, 0).is_empty());
    }
    assert_eq!(
        SizeTable::new(1, 1.0 / 256.0)?.offset_of(1),
        Some(1.0 / 256.0)
    );
    assert_eq!(
        SizeTable::new(1, 1_000_000.0)?.offset_of(1),
        Some(1_000_000.0)
    );
    Ok(())
}
