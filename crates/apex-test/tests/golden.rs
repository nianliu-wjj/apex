//! Exact pixel lengths, RGB tolerance and half-open masks.

use apex::core::{PhysicalSize, Rect};
use apex_test::{GoldenDiff, compare_golden};

#[test]
fn lengths_tolerance_and_first_mismatch_are_reported_exactly() {
    let size = PhysicalSize::new(2, 2);
    let config = GoldenDiff::default();
    assert_eq!(config.tolerance(), 3);
    assert!(config.masks().is_empty());
    let expected = [0; 4];
    let actual = [0xff00_0000, 0x0003_0303, 0x0000_0004, 0x0005_0000];
    let report = compare_golden(size, &actual, &expected, &config);
    assert!(!report.passed());
    assert_eq!(report.total_pixels(), 4);
    assert_eq!(report.compared_pixels(), 4);
    assert_eq!(report.mismatch_pixels(), 2);
    assert_eq!(report.max_channel_delta(), 5);
    assert_eq!(report.first_mismatch(), Some((0, 1)));
    for (actual, expected) in [(&actual[..3], &expected[..]), (&actual[..], &expected[..3])] {
        let rejected = compare_golden(size, actual, expected, &config);
        assert_eq!(rejected.compared_pixels(), 0);
        assert_eq!(rejected.mismatch_pixels(), 4);
        assert_eq!(rejected.max_channel_delta(), 255);
    }
    assert!(compare_golden(PhysicalSize::new(0, 0), &[], &[], &config).passed());
    assert!(!compare_golden(PhysicalSize::new(0, 0), &[0], &[], &config).passed());
}

#[test]
fn masks_exclude_only_pixels_inside_their_edges() -> Result<(), Box<dyn std::error::Error>> {
    let config = GoldenDiff::new(0).with_mask(Rect::from_xywh(0.0, 0.0, 1.0, 1.0).ok_or("mask")?);
    assert_eq!(config.masks().len(), 1);
    let report = compare_golden(PhysicalSize::new(2, 1), &[0xff_ffff, 1], &[0, 0], &config);
    assert_eq!(report.compared_pixels(), 1);
    assert_eq!(report.mismatch_pixels(), 1);
    assert_eq!(report.max_channel_delta(), 1);
    assert_eq!(report.first_mismatch(), Some((1, 0)));
    Ok(())
}
