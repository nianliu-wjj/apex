//! Tests for Domain 6 (`apex-markdown`): dual-view Markdown state machine & block input rules,
//! bidirectional sync scroll with 100ms echo suppression, preview edit write-back, Obsidian wiki
//! embed cycle detection, Marp slide deck, single-file HTML export, Mermaid preprocessor + pure
//! Rust SVG renderer with CJK/a11y/quotas, and TeX MathEngine with VList/macros/trust/speech/cache.

extern crate apex as apex_base;
use apex_base::markdown::{
    DiagramRegistry, MarkdownBudget, MarkdownViewMode, MathEngine, MathError, PreviewEditPatch,
    SourceAnchor, SyncScrollMap, VList, apply_block_input_rule, export_single_file_html,
    parse_marp_slides, parse_wiki_links, render_mermaid_to_svg, resolve_wiki_embed,
    sanitize_mermaid,
};

#[test]
fn markdown_studio_sync_scroll_wiki_marp_and_html_export_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 块级即时输入规则（MarkText 风格）与双视图模式。
    assert_eq!(apply_block_input_rule("## "), Some("heading:2"));
    assert_eq!(apply_block_input_rule("- [ ] "), Some("task_list"));
    assert_eq!(apply_block_input_rule("> "), Some("blockquote"));
    let _mode = MarkdownViewMode::LivePreview;

    // 2. 双向块对齐同步滚动 + 100ms 回声抑制防倒灌。
    let mut sync = SyncScrollMap::new(vec![
        SourceAnchor::new(0, 10, 0.0, 200.0),
        SourceAnchor::new(10, 30, 200.0, 600.0),
    ]);
    let preview_y = sync
        .source_line_to_preview_y(15.0, 1000)
        .ok_or("source->preview")?;
    assert!((preview_y - 300.0).abs() < 0.01);
    // 100ms 窗口内反向回声被抑制（返回 None），100ms 后恢复。
    assert!(sync.preview_y_to_source_line(300.0, 1050).is_none());
    let back_line = sync
        .preview_y_to_source_line(300.0, 1150)
        .ok_or("preview->source")?;
    assert!((back_line - 15.0).abs() < 0.01);

    // 3. 预览编辑精确回写源码。
    let src = "# Title\n\nOld body line\n\nFooter";
    let patched = PreviewEditPatch::new(2, 3, "Updated body line").apply(src);
    assert!(patched.contains("Updated body line"));
    assert!(patched.contains("Footer"));

    // 4. Obsidian Wiki 链接与深度 2 嵌入环检测。
    let links = parse_wiki_links("See [[NoteA]] and ![[NoteB#Intro]].");
    assert_eq!(links.len(), 2);
    assert!(links[1].is_embed());
    let cycle = resolve_wiki_embed("A", 2, |name| match name {
        "A" => Some("![[B]]".into()),
        "B" => Some("![[A]]".into()),
        _ => None,
    });
    assert!(cycle.had_cycle());

    // 5. Marp 幻灯片切页 + 单文件 HTML 导出 + 资源预算校验。
    let md = "---\nmarp: true\n---\n# Slide 1\n---\n# Slide 2\n```mermaid\ngraph TD\nA-->B\n```";
    let deck = parse_marp_slides(md);
    assert!(deck.is_marp());
    assert_eq!(deck.slides().len(), 2);

    let html = export_single_file_html(
        "Doc",
        "# Heading\n\nHello\n\n```mermaid\ngraph TD\nA-->B\n```",
    );
    assert!(html.contains("<style>"));
    assert!(html.contains("id=\"heading\""));
    assert!(html.contains("language-mermaid"));
    assert!(MarkdownBudget::DEFAULT.validate_input(md).is_ok());
    Ok(())
}

#[test]
fn mermaid_preprocessor_registry_and_pure_rust_svg_renderer_work()
-> Result<(), Box<dyn std::error::Error>> {
    let raw = "flowchart TD\nsubgraph 架构\nA[客户端] --> B[渲染器] & C[布局器];\nend\nclass A primary:::hot";
    let cleaned = sanitize_mermaid(raw);
    assert!(cleaned.contains("A[客户端] --> B[渲染器]"));
    assert!(cleaned.contains("A[客户端] --> C[布局器]"));

    let mut reg = DiagramRegistry::with_defaults();
    assert_eq!(reg.resolve_layout("unknown-algo"), "layered");
    reg.register_layout("elk-layered");
    assert_eq!(reg.resolve_layout("elk-layered"), "elk-layered");

    // 纯 Rust SVG 输出含中文 UTF-8 标签、暗色主题底色、子图边框与 a11y role/title/desc。
    let svg = render_mermaid_to_svg(raw, true)?;
    assert!(svg.contains("<svg"));
    assert!(svg.contains("role=\"img\""));
    assert!(svg.contains("<title>"));
    assert!(svg.contains("<desc>"));
    assert!(svg.contains("客户端"));
    assert!(svg.contains("架构"));

    // 超配额 DSL 返回错误或安全兜底而非 OOM。
    let huge = "A-->B\n".repeat(600);
    assert!(render_mermaid_to_svg(&huge, false).is_err());
    Ok(())
}

#[test]
fn math_engine_supports_vlist_macros_trust_speech_and_two_level_cache()
-> Result<(), Box<dyn std::error::Error>> {
    let mut engine = MathEngine::new();
    engine.define_macro("\\R", "\\mathbb{R}");
    engine.define_symbol("\\alpha", "α");
    engine.define_function("\\double", |arg| format!("2({arg})"));

    // 无限递归宏触发 max_expand 保护。
    engine.define_macro("\\loop", "\\loop");
    assert_eq!(
        engine.expand_macros("\\loop"),
        Err(MathError::MaxExpandExceeded)
    );

    // trust 回调集中管控 \href 与 \includegraphics。
    engine.set_trust_policy(|cmd, target| cmd == "\\href" && target.starts_with("https://"));
    assert!(engine.is_trusted("\\href", "https://apex.dev"));
    assert!(!engine.is_trusted("\\href", "javascript:alert(1)"));
    assert!(!engine.is_trusted("\\includegraphics", "/etc/passwd"));

    // VList 基线堆叠与口语化朗读文本。
    let speech = engine.to_speech("\\frac{a}{b} + x^2");
    assert!(speech.contains("over"));
    assert!(speech.contains("squared") || speech.contains("to the power"));

    let mut vlist = VList::new();
    vlist.push_box(12.0, 4.0, 20.0);
    vlist.push_box(8.0, 2.0, 20.0);
    assert!(vlist.total_height() >= 26.0);

    // 双层缓存（parse + output）：同公式重复渲染命中缓存。
    let _b1 = engine.layout_cached("\\frac{a}{b}", 16.0)?;
    let _b2 = engine.layout_cached("\\frac{a}{b}", 16.0)?;
    assert_eq!(engine.cache_hits(), 1);
    Ok(())
}
