//! Deterministic paragraph tests using the Cantarell subset from fontations.

use std::sync::Arc;

use apex_core::{Color, Point};
use apex_scene::BitmapFormat;
use apex_text::{TextError, TextStyle, TextSystem};

#[test]
fn shaping_cache_keeps_a_full_frame_of_short_labels() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    let style = cantarell();
    for _ in 0..2 {
        for index in 0..512 {
            system.shape(&format!("card {index}"), style, None)?;
        }
    }
    assert_eq!(*system.stats().shape_hits(), 512);
    assert_eq!(*system.stats().shape_misses(), 512);
    Ok(())
}

fn cantarell() -> TextStyle<'static> {
    TextStyle::with_all(Some("Cantarell"), 20.0, 400)
}

#[test]
fn width_and_direction_affect_layout_but_preserve_original_byte_offsets() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    assert!(matches!(
        system.register_font(vec![0, 1]),
        Err(TextError::FontData(2))
    ));
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let content = "fill fill fill";
    let wide = system.shape(content, cantarell(), None)?;
    let wrapped = system.shape(content, cantarell(), Some(wide.size()[0] * 0.5))?;
    let mut ranges = wide.line_ranges();
    assert_eq!(ranges.next(), Some(0..content.len()));
    assert_eq!(ranges.next(), None);
    assert!(wrapped.line_ranges().count() > 1);
    assert!(wrapped.size()[1] > wide.size()[1]);
    assert!(wide.first_baseline().is_some_and(|value| value > 0.0));
    assert_eq!(wide.byte_at(Point::default()), Some(0));
    assert_eq!(wide.byte_at(Point::new(20_000.0, 1.0)), Some(content.len()));
    assert_eq!(wide.byte_at(Point::new(f64::NAN, 0.0)), None);
    let mixed = "\u{05d0}\u{05d1} fill";
    let bidi = system.shape(mixed, cantarell(), None)?;
    assert!(bidi.is_rtl());
    for x in 0..(bidi.size()[0] as i32 + 2) {
        assert!(
            bidi.byte_at(Point::new(f64::from(x), 1.0))
                .is_some_and(|byte| mixed.is_char_boundary(byte))
        );
    }
    assert!(matches!(
        system.shape(content, cantarell(), Some(f32::NAN)),
        Err(TextError::WrapWidth(_))
    ));
    Ok(())
}

#[test]
fn atlas_pages_survive_motion_and_recolor_without_reshaping() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let a = system.shape("illi", cantarell(), None)?;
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
    let b = system.shape("illi", cantarell(), None)?;
    assert!(Arc::ptr_eq(&a, &b));
    let shifted = system.paint(
        &b,
        Point::new(32.0, 16.0),
        1.0,
        Color::rgb(220, 35, 40).into(),
    )?;
    assert_eq!(first[0].bitmap(), shifted[0].bitmap());
    assert_eq!(
        first[0].bounds().edges()[0] + 32.0,
        shifted[0].bounds().edges()[0]
    );
    assert_ne!(first[0].tint(), shifted[0].tint());
    let after = system.stats();
    assert_eq!(before.shape_misses(), after.shape_misses());
    assert_eq!(*after.shape_hits(), *before.shape_hits() + 1);
    assert_eq!(before.glyph_misses(), after.glyph_misses());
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
    assert_eq!(*system.stats().atlas_evictions(), 2);
    let reread = system.paint(&a, Point::default(), 1.0, Color::default().into())?;
    assert_ne!(first[0].bitmap(), reread[0].bitmap());
    assert_eq!(first[0].bitmap().bytes(), reread[0].bitmap().bytes());
    Ok(())
}

#[test]
fn subpixel_positioning_caches_four_quarter_pixel_phases() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    system.set_subpixel_x(true);
    assert!(system.subpixel_x());

    let shaped = system.shape("i", cantarell(), None)?;
    let p0 = system.paint(&shaped, Point::new(0.0, 0.0), 1.0, Color::default().into())?;
    let p1 = system.paint(&shaped, Point::new(0.25, 0.0), 1.0, Color::default().into())?;
    let p2 = system.paint(&shaped, Point::new(0.50, 0.0), 1.0, Color::default().into())?;
    let p3 = system.paint(&shaped, Point::new(0.75, 0.0), 1.0, Color::default().into())?;

    // 4 个 1/4 像素相位各自缓存并生成不同的光栅化图集页（像素覆盖分布不同）。
    assert_eq!(*system.stats().glyph_misses(), 4);
    assert_ne!(p0[0].bitmap(), p1[0].bitmap());
    assert_ne!(p1[0].bitmap(), p2[0].bitmap());
    assert_ne!(p2[0].bitmap(), p3[0].bitmap());
    assert_ne!(p0[0].bitmap().bytes(), p2[0].bitmap().bytes());

    // 平移整像素 +1.0（x = 1.25）必须命中相位 1，不产生新的光栅化 miss。
    let misses_before = *system.stats().glyph_misses();
    let p1_shifted = system.paint(&shaped, Point::new(1.25, 0.0), 1.0, Color::default().into())?;
    assert_eq!(*system.stats().glyph_misses(), misses_before);
    assert_eq!(p1[0].bitmap(), p1_shifted[0].bitmap());
    assert_eq!(p1[0].source(), p1_shifted[0].source());
    Ok(())
}

#[test]
fn color_glyphs_rasterize_into_dedicated_rgba_atlas_pages() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    // 使用 font-test-data 内置的 CBDT 彩色位图字体（以及 COLR 字体）验证 Rgba8Srgb 彩色图集路径。
    system.register_font(font_test_data::CBDT.to_vec())?;
    let family = system
        .family_names()
        .into_iter()
        .next()
        .unwrap_or_else(|| String::from("sans-serif"));
    let style = TextStyle::with_all(Some(&family), 32.0, 400);
    // CBDT 样例字体包含 emoji/彩色码点（如 U+261D / U+1F300 等），扫描首个产出彩色位图的样例字符。
    let mut color_quad = None;
    for candidate in [
        "\u{261d}",
        "\u{1f300}",
        "\u{1f600}",
        "A",
        "0",
        "\u{e000}",
        "\u{f0000}",
        "\u{f0001}",
    ] {
        let shaped = system.shape(candidate, style, None)?;
        let quads = system.paint(
            &shaped,
            Point::default(),
            1.0,
            Color::rgb(10, 20, 30).into(),
        )?;
        if let Some(quad) = quads
            .into_iter()
            .find(|q| q.bitmap().format() == BitmapFormat::Rgba8Srgb)
        {
            color_quad = Some(quad);
            break;
        }
    }
    let quad = color_quad.ok_or(TextError::RasterBudget)?;
    // 彩色字形必须进入 Rgba8Srgb 图集页，且不被单色前景色覆盖（tint 保持白色，仅保留 alpha）。
    assert_eq!(quad.bitmap().format(), BitmapFormat::Rgba8Srgb);
    assert_eq!(*quad.tint().color(), Color::rgb(255, 255, 255));
    Ok(())
}

#[test]
fn tabular_numbers_are_part_of_shaping_and_cache_identity() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let ordinary = system.shape("0123456789", cantarell(), None)?;
    let tabular = cantarell().with_tabular_numbers(true);
    let first = system.shape("0123456789", tabular, None)?;
    let second = system.shape("0123456789", tabular, None)?;
    assert!(!Arc::ptr_eq(&ordinary, &first));
    assert!(Arc::ptr_eq(&first, &second));
    Ok(())
}

#[test]
fn italic_shapes_distinguish_both_caches() -> Result<(), TextError> {
    let mut system = TextSystem::without_system_fonts();
    system.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let normal = cantarell();
    let italic = normal.with_italic(true);
    let label = "illi";
    let a = system.shape(label, normal, None)?;
    let b = system.shape(label, italic, None)?;
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(Arc::ptr_eq(&b, &system.shape(label, italic, None)?));
    let a = system.shape_for_viewport(1, label, normal, None)?;
    let b = system.shape_for_viewport(1, label, italic, None)?;
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(Arc::ptr_eq(
        &b,
        &system.shape_for_viewport(1, label, italic, None)?
    ));
    let a = system.paint(&a, Point::default(), 1.0, Color::default().into())?;
    let b = system.paint(&b, Point::default(), 1.0, Color::default().into())?;
    assert_eq!((a.len(), b.len()), (4, 4));
    // Both runs use the same regular face; the raster mask must actually widen on slant.
    let width = |glyph: &apex_scene::ImageQuad| glyph.source()[2] - glyph.source()[0];
    assert!(width(&b[0]) > width(&a[0]));
    Ok(())
}
