//! Font registration, cache invalidation and wrapping cache keys.

use apex_core::Point;
use apex_text::{TextError, TextStyle, TextSystem};
use std::sync::Arc;

#[test]
fn text_styles_and_font_registration_invalidate_only_cached_shapes() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    let style = TextStyle::default()
        .with_family(Some("Cantarell"))
        .with_size(20.0)
        .with_weight(500)
        .with_tabular_numbers(true);
    let first = system.shape("1234", style, None)?;
    let cached = system.shape("1234", style, None)?;
    assert!(Arc::ptr_eq(&first, &cached));
    assert_eq!(*system.stats().shape_hits(), 1);
    assert_eq!(*system.stats().shape_misses(), 1);
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let registered = system.shape("1234", style, None)?;
    assert!(!Arc::ptr_eq(&first, &registered));
    assert!(registered.first_baseline().is_some());
    assert_eq!(registered.byte_at(Point::new(1.0, f64::NAN)), None);
    let negative_zero = system.shape("1234", style, Some(-0.0))?;
    let positive_zero = system.shape("1234", style, Some(0.0))?;
    assert!(Arc::ptr_eq(&negative_zero, &positive_zero));
    assert_eq!(
        system.shape("", style, None)?.line_ranges().next(),
        Some(0..0)
    );
    Ok(())
}

#[test]
fn password_reveal_shapes_do_not_read_or_populate_the_text_layout_cache() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    let style = TextStyle::default();
    let synthetic = "synthetic-secret";
    let fresh = system.shape_uncached(synthetic, style, None)?;
    let cached = system.shape(synthetic, style, None)?;
    assert!(!Arc::ptr_eq(&fresh, &cached));
    let fresh_again = system.shape_uncached(synthetic, style, None)?;
    assert!(!Arc::ptr_eq(&fresh_again, &cached));
    assert!(Arc::ptr_eq(&cached, &system.shape(synthetic, style, None)?));
    Ok(())
}
