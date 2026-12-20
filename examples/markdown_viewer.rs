//! Platform smoke example (`docs/PLATFORM_SMOKE.md`): Markdown viewer rendering headings,
//! paragraphs, lists, and fenced code blocks via `apex-markdown` + `apex-runtime`.

use apex::components::{ColorToken, Element};
use apex::core::{Color, PhysicalSize};
use apex::markdown::{Block, Inline, StreamParser};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost, WindowOptions, run_view};

const SAMPLE_MD: &str = "\
# Apex Markdown Viewer

Retained GPU rendering with incremental CommonMark & GFM parsing.

- Zero idle frames when stationary
- High-refresh 120-180 Hz FramePacer
- Subpixel text shaping & color emoji

```rust
fn main() {
    let fps = 180;
}
```
";

fn flatten_inlines(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for span in inlines {
        match span {
            Inline::Text(t)
            | Inline::Emphasis(t)
            | Inline::Strong(t)
            | Inline::Code(t)
            | Inline::MathInline(t) => out.push_str(t),
            Inline::Link { label, .. } => out.push_str(label),
        }
    }
    out
}

fn main() -> anyhow::Result<()> {
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    let mut parser = StreamParser::new();
    let _ = parser.append(SAMPLE_MD);
    let mut rendered_blocks: Vec<(String, f32, bool)> = Vec::new();
    for block in parser.blocks() {
        match block {
            Block::Heading { level, inlines } => {
                let size = match level {
                    1 => 24.0,
                    2 => 20.0,
                    _ => 17.0,
                };
                rendered_blocks.push((flatten_inlines(inlines), size, false));
            }
            Block::Paragraph(inlines) => {
                rendered_blocks.push((flatten_inlines(inlines), 15.0, false));
            }
            Block::List { items, .. } => {
                for item in items {
                    rendered_blocks.push((format!("• {}", flatten_inlines(item)), 15.0, false));
                }
            }
            Block::CodeBlock { code, .. } => {
                rendered_blocks.push((code.clone(), 13.0, true));
            }
            Block::BlockQuote(inlines) => {
                rendered_blocks.push((format!("> {}", flatten_inlines(inlines)), 14.0, false));
            }
            Block::MathBlock(expr) => {
                rendered_blocks.push((expr.clone(), 14.0, true));
            }
            Block::ThematicBreak => {
                rendered_blocks.push(("────────".to_owned(), 12.0, false));
            }
        }
    }

    let graph = Reactive::default();
    let host = ViewHost::new(graph, move || {
        let children: Vec<Element> = rendered_blocks
            .iter()
            .map(|(text, size, is_code)| {
                let el = Element::text(text.clone())
                    .font_size(*size)
                    .foreground_token(ColorToken::Text);
                if *is_code {
                    el.padding(10.0)
                        .radius(6.0)
                        .background_token(ColorToken::Surface)
                } else {
                    el
                }
            })
            .collect();
        Element::column(children).padding(20.0).gap(10.0)
    });

    if headless {
        let size = PhysicalSize::new(720, 480);
        let mut host = host;
        let mut win = HeadlessWindow::new(size, Color::rgb(18, 22, 28));
        win.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(win.render()?);
        let summary = format!(
            "{{\"example\":\"markdown_viewer\",\"size\":\"{}x{}\",\"frames\":1,\"status\":\"ok\"}}\n",
            size.width(),
            size.height()
        );
        let _ = std::io::Write::write_all(&mut std::io::stdout(), summary.as_bytes());
        return Ok(());
    }

    let backend = if software {
        Backend::Software
    } else if std::env::args().any(|a| a == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex Markdown Viewer", 720, 480),
        backend,
        Color::rgb(18, 22, 28),
        host,
    )
    .map_err(|e| anyhow::anyhow!("{e:#}"))?;
    Ok(())
}
