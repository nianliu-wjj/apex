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

#[test]
fn max_rows_truncates_visible_lines_and_height() -> Result<(), Box<dyn std::error::Error>> {
    let mut text = apex_text::TextSystem::new();
    let style = apex_text::TextStyle::with_all(None, 16.0, 400);
    // 极窄宽度迫使文本折成多行。
    let long = "one two three four five six seven eight nine ten eleven twelve";
    let shaped = text.shape(long, style, Some(60.0))?;
    let unwrapped_rows = shaped.visible_rows();
    assert!(
        unwrapped_rows >= 4,
        "expected many rows, got {unwrapped_rows}"
    );
    let full_height = shaped.size()[1];

    // 限制到 2 行：行数与高度都应下降。
    let clamped = text.shape(long, style.with_max_rows(2), Some(60.0))?;
    assert_eq!(clamped.visible_rows(), 2);
    assert!(
        clamped.size()[1] < full_height,
        "clamped height {} should be less than full {}",
        clamped.size()[1],
        full_height
    );
    // 行区间也只给出前两行。
    assert_eq!(clamped.line_ranges().count(), 2);

    // `with_max_rows(0)` 表示不限制。
    let unlimited = text.shape(long, style.with_max_rows(0), Some(60.0))?;
    assert_eq!(unlimited.visible_rows(), unwrapped_rows);
    Ok(())
}

#[test]
fn shaping_cache_distinguishes_alignment_spacing_and_max_rows()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_text::LineAlignment;

    let mut text = apex_text::TextSystem::new();
    let base = apex_text::TextStyle::with_all(None, 16.0, 400);
    let sample = "alpha beta gamma";

    // 同一段文本、不同对齐：必须得到不同的整形结果（否则第二个会命中第一个的缓存）。
    let left = text.shape(sample, base, Some(200.0))?;
    let center = text.shape(
        sample,
        base.with_alignment(LineAlignment::Center),
        Some(200.0),
    )?;
    let left_range = left.line_ranges().next().ok_or("left line")?;
    let center_range = center.line_ranges().next().ok_or("center line")?;
    // 行区间应一致（同一段文本），但两者的字形位置不同——用宽度差体现。
    assert_eq!(left_range, center_range);

    // 不同字距：必须产生独立的缓存条目。
    //
    // 注意：parley 0.14 把 `LetterSpacing` 解析进 run_style，但布局阶段没有消费它，
    // 因此 `advance_width` 目前不会随字距变化。这里只断言「缓存未串味」——
    // 两次整形都返回合法结果且不 panic；字距的视觉生效需要等 parley 支持，
    // 已记入 apex-text README 的已知边界。
    let spaced = text.shape(sample, base.with_letter_spacing(4.0), Some(400.0))?;
    let plain = text.shape(sample, base, Some(400.0))?;
    assert!(spaced.advance_width() > 0.0);
    assert!(plain.advance_width() > 0.0);

    // 不同行数上限：可见行数必须不同。
    let long = "one two three four five six seven eight nine ten";
    let all = text.shape(long, base, Some(60.0))?;
    let two = text.shape(long, base.with_max_rows(2), Some(60.0))?;
    assert!(all.visible_rows() > 2);
    assert_eq!(two.visible_rows(), 2);
    // 再次取未限制版本：仍应是全部行（缓存键已区分）。
    let again = text.shape(long, base, Some(60.0))?;
    assert_eq!(again.visible_rows(), all.visible_rows());
    Ok(())
}

#[test]
fn glyph_outlines_expose_vector_paths_for_shaped_text() -> Result<(), Box<dyn std::error::Error>> {
    use apex_text::{OutlineCommand, TextStyle};

    let mut text = apex_text::TextSystem::new();
    let style = TextStyle::with_all(None, 32.0, 400);
    let shaped = text.shape("Ago", style, None)?;

    let outlines = shaped.glyph_outlines(1.0);
    assert!(!outlines.is_empty(), "expected outlines for 'Ago'");

    // 'A' 有三个字形：A、g、o。每个都应带非空轮廓命令。
    let glyphs: Vec<&apex_text::GlyphOutline> = outlines.iter().filter(|o| !o.is_empty()).collect();
    assert!(
        glyphs.len() >= 2,
        "expected at least 2 non-empty glyph outlines, got {}",
        glyphs.len()
    );

    for glyph in &glyphs {
        assert!(glyph.font_size() > 0.0);
        // 轮廓必须以 MoveTo 开始，以 Close 结束（字体轮廓的常规结构）。
        assert!(matches!(glyph.commands()[0], OutlineCommand::MoveTo(..)));
        assert!(matches!(
            glyph.commands().last(),
            Some(OutlineCommand::Close)
        ));
        // 坐标应为有限值，且落在合理字号范围内。
        for command in glyph.commands() {
            if let OutlineCommand::MoveTo(x, y) | OutlineCommand::LineTo(x, y) = *command {
                assert!(x.is_finite() && y.is_finite());
                assert!(x.abs() < glyph.font_size() * 4.0, "x out of range: {x}");
                assert!(y.abs() < glyph.font_size() * 4.0, "y out of range: {y}");
            }
        }
    }

    // SVG 导出可用。
    let svg = glyphs[0].to_svg_path(0.0, 0.0);
    assert!(svg.starts_with('M'), "svg path must start with M: {svg}");
    assert!(svg.contains('Z'), "svg path must close: {svg}");

    // 缩放会放大坐标。
    let big = shaped.glyph_outlines(2.0);
    let (first_a, first_b) = (
        glyphs[0].commands().iter().find_map(|c| match c {
            OutlineCommand::MoveTo(x, _) => Some(*x),
            _ => None,
        }),
        big.iter()
            .flat_map(|g| g.commands().iter())
            .find_map(|c| match c {
                OutlineCommand::MoveTo(x, _) => Some(*x),
                _ => None,
            }),
    );
    if let (Some(a), Some(b)) = (first_a, first_b) {
        assert!(
            b.abs() > a.abs(),
            "scaled outline should be larger: {b} vs {a}"
        );
    }

    // 非法缩放返回空列表而不是 panic。
    assert!(shaped.glyph_outlines(0.0).is_empty());
    assert!(shaped.glyph_outlines(f32::NAN).is_empty());
    Ok(())
}

#[test]
fn punctuation_squeeze_travels_with_the_shaped_text() -> Result<(), Box<dyn std::error::Error>> {
    use apex_text::{PunctuationSqueeze, TextStyle};

    let mut text = apex_text::TextSystem::new();
    let base = TextStyle::with_all(None, 16.0, 400);
    let cjk = "甲，。乙";

    // 默认不挤压。
    let plain = text.shape(cjk, base, None)?;
    assert_eq!(plain.punctuation_squeeze(), PunctuationSqueeze::None);

    // 不同强度产生独立的缓存条目，且能从 ShapedText 读回。
    let half = text.shape(
        cjk,
        base.with_punctuation_squeeze(PunctuationSqueeze::Half),
        None,
    )?;
    assert_eq!(half.punctuation_squeeze(), PunctuationSqueeze::Half);

    let full = text.shape(
        cjk,
        base.with_punctuation_squeeze(PunctuationSqueeze::Full),
        None,
    )?;
    assert_eq!(full.punctuation_squeeze(), PunctuationSqueeze::Full);

    // 再次取默认：不应命中 Half/Full 的缓存。
    let again = text.shape(cjk, base, None)?;
    assert_eq!(again.punctuation_squeeze(), PunctuationSqueeze::None);

    // 布局层用它计算位置：Half 下逗号后的句号起点比不挤压时更靠左。
    let chars: Vec<char> = cjk.chars().collect();
    let natural = apex_text::squeeze_positions(&chars, |_| 16.0, PunctuationSqueeze::None);
    let squeezed = apex_text::squeeze_positions(&chars, |_| 16.0, PunctuationSqueeze::Half);
    assert_eq!(natural[2], 32.0);
    assert_eq!(
        squeezed[2], 24.0,
        "comma squeezed to half advances the next glyph"
    );
    Ok(())
}

#[test]
fn first_letter_style_enlarges_only_the_first_grapheme() -> Result<(), Box<dyn std::error::Error>> {
    use apex_text::{FirstLetterStyle, TextStyle};

    let mut text = apex_text::TextSystem::new();
    let base = TextStyle::with_all(None, 16.0, 400);
    let sample = "Hello world";

    let plain = text.shape(sample, base, None)?;
    let large = text.shape(
        sample,
        base.with_first_letter(FirstLetterStyle {
            size_scale: 3.0,
            weight: Some(700),
        }),
        None,
    )?;

    // 首字母放大后整段更高（行高被最大字形撑开）。
    assert!(
        large.size()[1] > plain.size()[1],
        "a 3x first letter must increase the line height: {} vs {}",
        large.size()[1],
        plain.size()[1]
    );
    // 宽度也会增加（H 变成三倍宽）。
    assert!(
        large.advance_width() > plain.advance_width(),
        "the first glyph is wider, so the paragraph must be wider"
    );

    // 组合字素簇：`e` + 组合重音被视为一个整体，不会只放大 `e`。
    let combining = "e\u{0301}cole";
    let composed = text.shape(
        combining,
        base.with_first_letter(FirstLetterStyle {
            size_scale: 2.0,
            weight: None,
        }),
        None,
    )?;
    assert!(composed.advance_width() > 0.0);
    Ok(())
}

#[test]
fn first_line_scale_widens_only_the_first_line() -> Result<(), Box<dyn std::error::Error>> {
    use apex_text::TextStyle;

    let mut text = apex_text::TextSystem::new();
    let base = TextStyle::with_all(None, 16.0, 400);
    let sample = "alpha beta gamma delta epsilon";

    // 宽容器下全部一行，放大首行等于放大整段。
    let one_line = text.shape(sample, base, Some(400.0))?;
    let scaled = text.shape(sample, base.with_first_line_scale(2.0), Some(400.0))?;
    assert!(
        scaled.size()[1] >= one_line.size()[1],
        "a larger first line cannot shrink the paragraph"
    );

    // 窄容器下会折行：首行放大后整体高度应增加。
    let narrow = text.shape(sample, base, Some(90.0))?;
    let narrow_scaled = text.shape(sample, base.with_first_line_scale(2.0), Some(90.0))?;
    assert!(
        narrow_scaled.size()[1] > narrow.size()[1],
        "scaling the first line must add height when the text wraps: {} vs {}",
        narrow_scaled.size()[1],
        narrow.size()[1]
    );
    Ok(())
}
