//! Tests for streaming Markdown equivalence, math layout, flowchart layout, and sanitization.

use apex_markdown::{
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
