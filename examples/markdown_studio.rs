//! Real Application #1: Multi-Document Markdown Studio (LiveMD-class workbench).
//! Combines `apex-editor`, `apex-markdown`, `apex-app` (WorkspaceManager, Navigator, CommandRegistry, I18n),
//! and `apex-runtime` with `--headless` automated verification.

use apex::app::{
    CommandEntry, CommandRegistry, GuardOutcome, I18n, LocaleCatalog, NavNode, NavTarget,
    Navigator, WorkspaceManager,
};
use apex::components::{ColorToken, Direction, Element};
use apex::core::{Color, PhysicalSize};
use apex::editor::EditorState;
use apex::markdown::{Block, StreamParser};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost, WindowOptions, run_view};

fn main() -> anyhow::Result<()> {
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    // 1. Multi-tab workspace + unsaved navigation guard + I18n + Command Palette.
    let mut ws = WorkspaceManager::new();
    ws.open_window("studio", "Apex Markdown Studio");
    ws.open_tab("studio", "readme", "README.md", "/doc/readme");
    ws.open_tab("studio", "notes", "NOTES.md", "/doc/notes");
    ws.set_tab_dirty("readme", true);

    let mut nav = Navigator::new(
        vec![
            NavNode::new("/doc/readme", "README.md"),
            NavNode::new("/doc/notes", "NOTES.md"),
        ],
        "/doc/readme",
    );
    let _ = nav.navigate(NavTarget::new("/doc/notes"));
    assert_eq!(nav.back(), GuardOutcome::Continue);

    let mut cmds = CommandRegistry::new();
    cmds.register(
        CommandEntry::new(
            "doc.save",
            "Save Document",
            "File",
            "Save active Markdown buffer",
        )
        .with_shortcut("Ctrl+S", "editor"),
        || {},
    )?;
    assert_eq!(cmds.search("markdown").len(), 1);

    let mut i18n = I18n::new(
        LocaleCatalog::new("zh-CN", Direction::Ltr)
            .with_message("title", "Apex Markdown 工作台")
            .with_message("preview", "实时预览"),
    );
    i18n.register(
        LocaleCatalog::new("en-US", Direction::Ltr)
            .with_message("title", "Apex Markdown Studio")
            .with_message("preview", "Live Preview"),
    );

    // 2. Real Rope editor + streaming Markdown parser.
    let editor =
        EditorState::new("# Apex Studio\n\n- Retained GPU scene\n- Streaming **Markdown**");
    let mut stream = StreamParser::new();
    let _ = stream.append(&editor.doc().to_string_owned());
    let block_count = stream.blocks().len();
    let heading_preview = match stream.blocks().first() {
        Some(Block::Heading { level, .. }) => format!("H{level} parsed ({block_count} blocks)"),
        _ => format!("{block_count} blocks"),
    };

    let title = i18n.tr("title").to_owned();
    let preview_label = i18n.tr("preview").to_owned();
    let doc_text = editor.doc().to_string_owned();
    let tab_count = ws.tab_count();

    let graph = Reactive::default();
    let host = ViewHost::new(graph, move || {
        Element::column([
            Element::text(format!("{title} ({tab_count} tabs)"))
                .font_size(20.0)
                .foreground_token(ColorToken::Action),
            Element::row([
                Element::column([
                    Element::text("Editor Buffer").foreground_token(ColorToken::Text),
                    Element::text(doc_text.clone())
                        .padding(10.0)
                        .background_token(ColorToken::Surface),
                ])
                .width(340.0)
                .gap(6.0),
                Element::column([
                    Element::text(preview_label.clone()).foreground_token(ColorToken::Text),
                    Element::text(heading_preview.clone())
                        .padding(10.0)
                        .background_token(ColorToken::Surface),
                ])
                .width(340.0)
                .gap(6.0),
            ])
            .gap(12.0),
        ])
        .padding(16.0)
        .gap(12.0)
    });

    if headless {
        let size = PhysicalSize::new(760, 420);
        let mut host = host;
        let mut win = HeadlessWindow::new(size, Color::rgb(245, 248, 252));
        win.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(win.render()?);
        let summary = format!(
            "{{\"example\":\"markdown_studio\",\"size\":\"{}x{}\",\"frames\":1,\"status\":\"ok\"}}\n",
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
        WindowOptions::new("Apex Markdown Studio", 760, 420),
        backend,
        Color::rgb(245, 248, 252),
        host,
    )
    .map_err(|e| anyhow::anyhow!("{e:#}"))?;
    Ok(())
}
