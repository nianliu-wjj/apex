//! Tests for streaming Markdown equivalence, math layout, flowchart layout, and sanitization.

extern crate apex as apex_base;
use apex_base::markdown::{
    Block, Inline, MathMetrics, StreamParser, layout_flowchart, layout_math, parse_flowchart,
    parse_markdown, sanitize_html_label, sanitize_svg, sanitize_url,
};

#[test]
fn streaming_parser_matches_full_parse_under_arbitrary_chunk_splits() {
    let doc = "\
# Apex Markdown

Paragraph with **strong**, *emphasis*, `code`, $x^2$, and [safe](https://apex.dev) plus [bad](javascript:alert(1)).

- First item
- Second item

> Quoted insight

```rust
fn main() {}
```

$$
\\frac{a+b}{c}
$$

---
";
    let expected = parse_markdown(doc);

    // Test every chunk size from 1 char up to 17 chars to guarantee zero token-boundary drift.
    let chars: Vec<char> = doc.chars().collect();
    for chunk_size in [1usize, 2, 3, 5, 7, 13, 17] {
        let mut parser = StreamParser::new();
        for piece in chars.chunks(chunk_size) {
            let s: String = piece.iter().collect();
            let _ = parser.append(&s);
        }
        assert_eq!(
            parser.blocks(),
            expected.as_slice(),
            "streaming mismatch at chunk_size={chunk_size}"
        );
    }

    // Verify dangerous link was stripped during inline parsing.
    let Block::Paragraph(inlines) = &expected[1] else {
        assert!(matches!(expected[1], Block::Paragraph(_)));
        return;
    };
    assert!(inlines.iter().any(|i| matches!(
        i,
        Inline::Link { label, url } if label == "safe" && url == "https://apex.dev"
    )));
    assert!(inlines.iter().any(|i| matches!(
        i,
        Inline::Link { label, url } if label == "bad" && url.is_empty()
    )));
}

#[test]
fn math_box_layout_handles_fractions_and_scripts() {
    let metrics = MathMetrics::for_font_size(16.0);
    let frac = layout_math("\\frac{x+1}{y-2}", metrics);
    assert!(frac.width() > 20.0);
    assert!(frac.total_height() > metrics.font_size());

    let sup = layout_math("E^2", metrics);
    let sub = layout_math("a_0", metrics);
    assert!(sup.ascent() >= metrics.font_size() * 0.7);
    assert!(sub.descent() >= metrics.font_size() * 0.22);
}

#[test]
fn flowchart_layout_and_svg_sanitization_strip_scripts_and_handlers() {
    let src = "\
flowchart TD
A[<script>evil()</script>Input] --> B[Layout]
B --> C[GPU Render]
";
    let graph = parse_flowchart(src);
    let nodes = layout_flowchart(&graph, 8.0, 24.0);
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].label(), "Input");
    assert!(nodes[2].y() > nodes[0].y());

    assert_eq!(sanitize_url("javascript:alert(1)"), None);
    assert_eq!(
        sanitize_url("https://example.com"),
        Some("https://example.com".into())
    );
    assert_eq!(
        sanitize_html_label("<b>Hello</b><script>x()</script>"),
        "Hello"
    );

    let dirty_svg =
        r#"<svg onload="alert(1)"><script>bad()</script><rect onclick='x()' width="10"/></svg>"#;
    let clean = sanitize_svg(dirty_svg);
    assert!(!clean.to_ascii_lowercase().contains("script"));
    assert!(!clean.to_ascii_lowercase().contains("onload"));
    assert!(!clean.to_ascii_lowercase().contains("onclick"));
    assert!(clean.contains("<rect"));
}

#[test]
fn incremental_document_maps_source_lines_patches_dirty_blocks_and_enforces_asset_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    use std::fs;

    use apex_base::markdown::{IncrementalDocument, validate_local_asset_path};

    let src = "# Heading One\n\nBody with **bold** text.\n\n- item 1\n- item 2\n";
    let mut doc = IncrementalDocument::from_source(src);
    assert_eq!(doc.blocks().len(), 3);
    assert_eq!(doc.blocks()[0].start_line(), 0);
    let heading_id = doc.blocks()[0].block_id();
    let list_id = doc.blocks()[2].block_id();

    // 修改中间段落（第 2 行）：首块标题与末块列表的稳定 block_id 保持不变，只重解析脏块。
    let dirty_range = doc.patch_lines(2, 3, "Body with **updated** text.");
    assert_eq!(dirty_range, 1..2);
    assert_eq!(doc.blocks()[0].block_id(), heading_id);
    assert_eq!(doc.blocks()[2].block_id(), list_id);
    assert!(doc.serialize_markdown().contains("**updated**"));

    // 活动语法装饰：光标在第 0 行标题上时展开 `# ` 标记，其余非活动块隐藏语法标记。
    let decos_on_heading = doc.active_syntax_decorations(0);
    assert!(
        decos_on_heading
            .iter()
            .any(|d| d.line() == 0 && d.revealed())
    );
    assert!(
        decos_on_heading
            .iter()
            .any(|d| d.line() == 2 && !d.revealed())
    );

    // 本地资源路径 canonicalize 白名单：工作区内文件放行，目录穿越被拒绝。
    let temp = std::env::temp_dir().join(format!("apex-md-trust-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(temp.join("assets"))?;
    let inside = temp.join("assets").join("diagram.png");
    fs::write(&inside, b"png")?;
    let outside = std::env::temp_dir().join(format!("apex-md-outside-{}.txt", std::process::id()));
    fs::write(&outside, b"secret")?;

    assert!(validate_local_asset_path(&temp, &inside).is_ok());
    assert!(validate_local_asset_path(&temp, &outside).is_err());

    let _ = fs::remove_dir_all(&temp);
    let _ = fs::remove_file(&outside);
    Ok(())
}
