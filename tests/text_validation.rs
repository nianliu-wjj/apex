//! Paragraph input limits and failed font/raster operations.

use std::sync::Arc;

use apex::core::{Color, Point};
use apex::text::{MAX_TEXT_BYTES, TextError, TextStyle, TextSystem};

#[test]
fn invalid_inputs_do_not_poison_shaping_cache() -> Result<(), TextError> {
    let mut text = TextSystem::without_system_fonts();
    let style = TextStyle::default();
    let label = "A\u{00e9}";
    let before = text.shape(label, style, None)?;
    assert!(
        matches!(text.shape(&"a".repeat(MAX_TEXT_BYTES + 1), style, None), Err(TextError::TextLength(n)) if n == MAX_TEXT_BYTES + 1)
    );
    assert!(matches!(
        text.shape(label, style.with_family(Some(&"x".repeat(513))), None),
        Err(TextError::FamilyLength(513))
    ));
    assert!(matches!(
        text.shape(label, style.with_size(f32::NAN), None),
        Err(TextError::FontSize(_))
    ));
    assert!(matches!(
        text.shape(label, style.with_weight(0), None),
        Err(TextError::FontWeight(0))
    ));
    for width in [-1.0, f32::INFINITY] {
        assert!(matches!(
            text.shape(label, style, Some(width)),
            Err(TextError::WrapWidth(_))
        ));
    }
    assert!(matches!(
        text.register_font(vec![0; 8]),
        Err(TextError::FontData(8))
    ));
    let color = Color::rgb(0, 0, 0).into();
    for scale in [0.0, f64::INFINITY, 17.0] {
        assert!(matches!(
            text.paint(&before, Point::new(0.0, 0.0), scale, color),
            Err(TextError::RasterScale(_))
        ));
    }
    assert_eq!(before.byte_at(Point::new(f64::NAN, 0.0)), None);
    assert!(Arc::ptr_eq(&before, &text.shape(label, style, None)?));
    Ok(())
}
