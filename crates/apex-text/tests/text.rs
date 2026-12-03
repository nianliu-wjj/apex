//! Deterministic paragraph tests using the Cantarell subset from fontations.

use std::sync::Arc;

use apex_core::{Color, Point};
use apex_scene::BitmapFormat;
use apex_text::{TextError, TextStyle, TextSystem};

const CANTARELL: TextStyle<'static> = TextStyle {
    family: Some("Cantarell"),
    size: 20.0,
    weight: 400,
};

#[test]
fn width_and_direction_affect_layout_but_preserve_original_byte_offsets() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    assert!(matches!(
        system.register_font(vec![0, 1]),
        Err(TextError::FontData(2))
    ));
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let content = "fill fill fill";
    let wide = system.shape(content, CANTARELL, None)?;
    let wrapped = system.shape(content, CANTARELL, Some(wide.size()[0] * 0.5))?;
    let mut ranges = wide.line_ranges();
    assert_eq!(ranges.next(), Some(0..content.len()));
    assert_eq!(ranges.next(), None);
    assert!(wrapped.line_ranges().count() > 1);
    assert!(wrapped.size()[1] > wide.size()[1]);
    assert!(wide.first_baseline().is_some_and(|value| value > 0.0));
    assert_eq!(wide.byte_at(Point::default()), Some(0));
    assert_eq!(
        wide.byte_at(Point {
            x: 20_000.0,
            y: 1.0
        }),
        Some(content.len())
    );
    assert_eq!(
        wide.byte_at(Point {
            x: f64::NAN,
            y: 0.0
        }),
        None
    );
    let mixed = "\u{05d0}\u{05d1} fill";
    let bidi = system.shape(mixed, CANTARELL, None)?;
    assert!(bidi.is_rtl());
    for x in 0..(bidi.size()[0] as i32 + 2) {
        assert!(
            bidi.byte_at(Point {
                x: f64::from(x),
                y: 1.0
            })
            .is_some_and(|byte| mixed.is_char_boundary(byte))
        );
    }
    assert!(matches!(
        system.shape(content, CANTARELL, Some(f32::NAN)),
        Err(TextError::WrapWidth(_))
    ));
    Ok(())
}

#[test]
fn atlas_pages_survive_motion_and_recolor_without_reshaping() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let a = system.shape("illi", CANTARELL, None)?;
    let first = system.paint(&a, Point::default(), 1.0, Color::default().into())?;
    assert_eq!(first.len(), 4);
    assert!(
        first
            .iter()
            .all(|glyph| glyph.bitmap() == first[0].bitmap())
    );
    assert_eq!(first[0].bitmap().format(), BitmapFormat::Mask8);
    assert!(first[0].bitmap().bytes().iter().any(|&alpha| alpha > 0));
    assert_eq!(first[0].source(), first[3].source());
    let before = system.stats();
    let b = system.shape("illi", CANTARELL, None)?;
    assert!(Arc::ptr_eq(&a, &b));
    let shifted = system.paint(
        &b,
        Point { x: 32.0, y: 16.0 },
        1.0,
        Color {
            red: 220,
            green: 35,
            blue: 40,
        }
        .into(),
    )?;
    assert_eq!(first[0].bitmap(), shifted[0].bitmap());
    assert_eq!(
        first[0].bounds().edges()[0] + 32.0,
        shifted[0].bounds().edges()[0]
    );
    assert_ne!(first[0].tint(), shifted[0].tint());
    let after = system.stats();
    assert_eq!(before.shape_misses, after.shape_misses);
    assert_eq!(after.shape_hits, before.shape_hits + 1);
    assert_eq!(before.glyph_misses, after.glyph_misses);
    let high_dpi = system.paint(&a, Point::default(), 1.5, Color::default().into())?;
    assert_ne!(first[0].bitmap(), high_dpi[0].bitmap());
    for i in 0..32 {
        system.paint(
            &a,
            Point::default(),
            2.0 + f64::from(i) / 16.0,
            Color::default().into(),
        )?;
    }
    assert_eq!(system.stats().atlas_evictions, 2);
    let reread = system.paint(&a, Point::default(), 1.0, Color::default().into())?;
    assert_ne!(first[0].bitmap(), reread[0].bitmap());
    assert_eq!(first[0].bitmap().bytes(), reread[0].bitmap().bytes());
    Ok(())
}
