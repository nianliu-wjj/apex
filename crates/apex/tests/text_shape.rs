//! Font registration, cache invalidation and wrapping cache keys.

use apex::core::Point;
use apex::text::{TextDecoration, TextError, TextLineHeight, TextStyle, TextSystem};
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

#[test]
fn quantized_normal_line_metrics_match_chrome_and_keep_unrounded_advances() -> Result<(), TextError>
{
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    // Chrome 158; see evidence/parity/galaxy/typography/chrome-normal.json.
    for (size, width, height, baseline) in [
        (14.0, 11.234375, 17.0, 14.0),
        (15.0, 12.03125, 18.0, 15.0),
        (16.0, 12.84375, 19.0, 16.0),
        (17.0, 13.640625, 21.0, 17.0),
        (18.0, 14.4375, 22.0, 18.0),
        (20.0, 16.046875, 24.0, 20.0),
    ] {
        let base = TextStyle::with_all(Some("Cantarell"), size, 400);
        for viewport in [false, true] {
            let mut shape = |style| {
                if viewport {
                    fonts.shape_for_viewport(0, "ill", style, None)
                } else {
                    fonts.shape("ill", style, None)
                }
            };
            let fractional = shape(base)?;
            let quantized = base.with_quantized_layout(true);
            let rounded = shape(quantized)?;
            assert_eq!(rounded.size()[1], height, "{size}");
            assert_eq!(rounded.first_baseline(), Some(baseline), "{size}");
            assert_eq!(rounded.size()[0], fractional.size()[0]);
            assert!((rounded.size()[0] - width).abs() <= 1.0 / 64.0, "{size}");
            assert!(Arc::ptr_eq(&rounded, &shape(quantized)?));
            assert!(Arc::ptr_eq(&fractional, &shape(base)?));
        }
    }
    Ok(())
}

#[test]
fn line_height_and_alignment_are_part_of_both_shape_caches() -> Result<(), TextError> {
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let base = TextStyle::with_all(Some("Cantarell"), 16.0, 400);
    let tall = base.with_line_height(TextLineHeight::relative(1.5));
    let centered = tall.with_centered_lines(true);
    let label = "fill fill\nfill";
    let wrap = Some(104.0);
    for viewport in [false, true] {
        let mut shape = |style| {
            if viewport {
                fonts.shape_for_viewport(3, label, style, wrap)
            } else {
                fonts.shape(label, style, wrap)
            }
        };
        let normal = shape(base)?;
        let start = shape(tall)?;
        let center = shape(centered)?;
        assert_ne!(normal.first_baseline(), start.first_baseline());
        assert!(!Arc::ptr_eq(&start, &center));
        assert!(Arc::ptr_eq(&center, &shape(centered)?));
        assert_eq!(center.line_ranges().count(), 2);
        assert!((center.size()[1] - 48.0).abs() <= f32::EPSILON);
        let rects: Vec<_> = center.decoration_rects(TextDecoration::Underline).collect();
        assert_eq!(rects.len(), 2);
        assert!(rects[1].edges()[0] > rects[0].edges()[0]);
        for rect in &rects {
            let [l, _, r, _] = rect.edges();
            assert!((l + r - 104.0).abs() < 0.001);
        }
        assert!((rects[1].edges()[1] - rects[0].edges()[1] - 24.0).abs() < 0.001);
    }
    let absolute = fonts.shape_uncached(
        label,
        base.with_line_height(TextLineHeight::absolute(24.0))
            .with_centered_lines(true),
        wrap,
    )?;
    let relative = fonts.shape(label, centered, wrap)?;
    assert_eq!(absolute.size(), relative.size());
    assert_eq!(absolute.first_baseline(), relative.first_baseline());
    assert_eq!(
        absolute
            .decoration_rects(TextDecoration::Underline)
            .collect::<Vec<_>>(),
        relative
            .decoration_rects(TextDecoration::Underline)
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn invalid_line_heights_do_not_enter_any_shape_cache() -> Result<(), TextError> {
    let mut text = TextSystem::without_system_fonts();
    for height in [
        TextLineHeight::relative(-1.0),
        TextLineHeight::relative(f32::MAX),
        TextLineHeight::absolute(f32::NAN),
        TextLineHeight::absolute(1_048_577.0),
    ] {
        let style = TextStyle::default().with_line_height(height);
        assert!(matches!(
            text.shape("fill", style, None),
            Err(TextError::LineHeight(_))
        ));
        assert!(matches!(
            text.shape_uncached("fill", style, None),
            Err(TextError::LineHeight(_))
        ));
        assert!(matches!(
            text.shape_for_viewport(9, "fill", style, None),
            Err(TextError::LineHeight(_))
        ));
    }
    text.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let zero = TextStyle::with_all(Some("Cantarell"), 16.0, 400)
        .with_line_height(TextLineHeight::absolute(0.0));
    assert!(text.shape("fill", zero, None)?.size()[1].abs() <= f32::EPSILON);
    Ok(())
}
