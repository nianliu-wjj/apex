//! Tests for Kinsoku/UAX#14 line breaking, splitText accessibility, rich inline spans/links,
//! monospace cell metrics, extended glyph keys, font aliases, viewport-partitioned & line-level
//! shaping caches, and incremental atlas dirty rects.

use apex_core::{Color, Point, Rgba};
use apex_text::{
    ExtendedGlyphKey, LineLayoutCache, MonoCellMetrics, RichLineLayout, RichTextSpan,
    SplitGranularity, TextDecoration, TextStyle, TextSystem, split_text, wrap_lines_kinsoku,
};

#[test]
fn kinsoku_line_breaking_forbids_closing_punct_at_line_start_and_opening_at_line_end() {
    // 每汉字宽 10px，最大宽 40px（正常每行 4 字），但第 5 字是中文句号“。”，禁止落到次行行首。
    let text = "中文排版。下一行";
    let lines = wrap_lines_kinsoku(text, 40.0, |_| 10.0);
    assert!(lines.len() >= 2);
    for line in &lines {
        let first = line.text().chars().next();
        assert_ne!(
            first,
            Some('。'),
            "closing punctuation must not start a wrapped line: {:?}",
            lines
        );
    }

    // 开括号“（”禁止留在行尾，应随后续字符一起移至下一行。
    let open_text = "测试内容（说明）";
    let open_lines = wrap_lines_kinsoku(open_text, 50.0, |_| 10.0);
    for (idx, line) in open_lines.iter().enumerate() {
        if idx + 1 < open_lines.len() {
            assert_ne!(
                line.text().chars().last(),
                Some('（'),
                "opening punctuation must not end a non-final line: {:?}",
                open_lines
            );
        }
    }
}

#[test]
fn split_text_preserves_accessible_source_and_marks_pieces_aria_hidden() {
    let source = "Hello world\nApex UI";
    let by_line = split_text(source, SplitGranularity::Lines);
    assert_eq!(by_line.accessible_label(), source);
    assert!(by_line.aria_hidden_pieces());
    assert_eq!(by_line.pieces().len(), 2);
    assert_eq!(by_line.pieces()[0].text(), "Hello world");
    assert_eq!(by_line.pieces()[1].text(), "Apex UI");

    let by_word = split_text(source, SplitGranularity::Words);
    assert_eq!(by_word.pieces().len(), 4);
    let by_char = split_text("A中!", SplitGranularity::Chars);
    assert_eq!(by_char.pieces().len(), 3);
    assert_eq!(by_char.pieces()[1].text(), "中");
}

#[test]
fn rich_line_layout_supports_links_decorations_tabular_and_mono_cell_metrics() {
    let mut line = RichLineLayout::new();
    line.push_span(
        RichTextSpan::new("See ", Color::rgb(220, 220, 220)).with_decoration(TextDecoration::None),
    );
    line.push_span(
        RichTextSpan::new("docs", Color::rgb(64, 158, 255))
            .with_decoration(TextDecoration::Underline)
            .with_link("https://apex.dev/docs"),
    );
    line.push_span(
        RichTextSpan::new(" 12345", Color::rgb(180, 180, 180))
            .with_decoration(TextDecoration::LineThrough)
            .with_tabular_numbers(true),
    );
    assert_eq!(line.plain_text(), "See docs 12345");
    assert_eq!(line.hit_test_link(5), Some("https://apex.dev/docs"));
    assert_eq!(line.hit_test_link(1), None);
    assert_eq!(line.spans().len(), 3);

    let metrics = MonoCellMetrics::from_font_size(14.0, 1.4);
    assert!(*metrics.cell_width() > 0.0);
    assert!(*metrics.line_height() >= 14.0);
    let snapped = metrics.dpi_snapped_baseline(2.0);
    assert!((snapped * 2.0 - (snapped * 2.0).round()).abs() < 1e-4);

    let k1 = ExtendedGlyphKey::new('A', Color::rgb(255, 255, 255), Color::rgb(0, 0, 0), 0b01);
    let k2 = ExtendedGlyphKey::new('A', Color::rgb(0, 255, 0), Color::rgb(0, 0, 0), 0b01);
    assert_ne!(k1, k2);
}

#[test]
fn font_alias_viewport_cache_line_cache_and_atlas_dirty_rects_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut text = TextSystem::without_system_fonts();
    text.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "ApexUI")?;
    assert!(text.resolve_font_alias("ApexUI").is_some());

    let style = TextStyle::with_all(Some("ApexUI"), 16.0, 400);
    // 不同 viewport 分区独立缓存，交替塑形互不驱逐。
    let vp1_a = text.shape_for_viewport(1, "Viewport One", style, None)?;
    let vp2_a = text.shape_for_viewport(2, "Viewport Two", style, None)?;
    let hits_before = *text.stats().shape_hits();
    let vp1_b = text.shape_for_viewport(1, "Viewport One", style, None)?;
    let vp2_b = text.shape_for_viewport(2, "Viewport Two", style, None)?;
    assert_eq!(vp1_a.size(), vp1_b.size());
    assert_eq!(vp2_a.size(), vp2_b.size());
    assert!(*text.stats().shape_hits() >= hits_before + 2);

    // 行级复用缓存命中单行。
    let mut line_cache = LineLayoutCache::new(64);
    let l1 = line_cache.get_or_shape(&mut text, "Reusable Line", style, Some(200.0))?;
    let l2 = line_cache.get_or_shape(&mut text, "Reusable Line", style, Some(200.0))?;
    assert_eq!(l1.size(), l2.size());
    assert_eq!(line_cache.misses(), 1);
    assert_eq!(line_cache.hits(), 1);

    // 绘制新增字形应产生非空增量图集脏矩形，消费后清空。
    let _quads = text.paint(
        &vp1_a,
        Point::ZERO,
        1.0,
        Rgba::from(Color::rgb(255, 255, 255)),
    )?;
    let dirty = text.take_atlas_dirty_rects();
    assert!(!dirty.is_empty());
    assert!(text.take_atlas_dirty_rects().is_empty());
    Ok(())
}

#[test]
fn atlas_dirty_regions_carry_their_page_bitmap_and_shrink_after_a_repaint()
-> Result<(), Box<dyn std::error::Error>> {
    let mut text = apex_text::TextSystem::new();
    let style = apex_text::TextStyle::with_all(None, 16.0, 400);
    let shaped = text.shape("Hello atlas", style, Some(400.0))?;
    let origin = apex_core::Point::new(0.0, 20.0);
    let color = apex_core::Rgba::new(apex_core::Color::rgb(0, 0, 0), 255);
    let quads = text.paint(&shaped, origin, 1.0, color)?;
    assert!(!quads.is_empty(), "expected glyph quads");

    let regions = text.take_atlas_dirty_regions();
    assert!(
        !regions.is_empty(),
        "first paint must produce atlas dirty regions"
    );
    for (bitmap, rect) in &regions {
        // 位图必须非空，且脏区落在位图范围内。
        let size = bitmap.size();
        let (w, h) = (*size.width(), *size.height());
        let [x, y] = *rect.origin();
        let [rw, rh] = *rect.extent();
        assert!(w > 0 && h > 0, "atlas page bitmap must be non-empty");
        assert!(x + rw <= w, "dirty rect exceeds page width");
        assert!(y + rh <= h, "dirty rect exceeds page height");
    }
    // 取走后再取应为空。
    assert!(text.take_atlas_dirty_regions().is_empty());

    // 同一段文本重绘：字形已在图集里，不应产生新脏区。
    let _ = text.paint(&shaped, origin, 1.0, color)?;
    assert!(
        text.take_atlas_dirty_regions().is_empty(),
        "repainting cached glyphs must not mark the atlas dirty"
    );
    Ok(())
}
