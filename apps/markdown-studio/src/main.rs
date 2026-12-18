//! 独立真实应用 #1：Apex Markdown Studio（多文档 Markdown 编辑器与实时预览工作台）。
//!
//! 集成 `apex-editor`、`apex-markdown`、`apex-app`（`PlatformRuntime`、`WorkspaceManager`、
//! `Navigator`、`CommandRegistry`、`I18n`）、`apex-components` 与 `apex-runtime`。

use std::io::{self, Write};
use std::time::Instant;

use apex_app::{
    CommandEntry, CommandRegistry, GuardOutcome, I18n, LocaleCatalog, NavNode, NavTarget,
    Navigator, PlatformRuntime, WorkspaceManager,
};
use apex_components::widgets::{
    BaseState, FindModel, MarkdownViewModel, Variant, WidgetSize, button_view, find_bar_view,
    markdown_view,
};
use apex_components::{ColorToken, Direction, Element, UiConfig};
use apex_core::{Color, PhysicalSize};
use apex_editor::EditorState;
use apex_markdown::{Block, StreamParser};
use apex_platform::{Backdrop, WindowOptions};
use apex_reactive::Reactive;
use apex_runtime::{Backend, HeadlessWindow, ViewHost, run_view};

const WINDOW_WIDTH: u32 = 960;
const WINDOW_HEIGHT: u32 = 640;

fn main() -> anyhow::Result<()> {
    let started = Instant::now();
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    // 1. 跨平台宿主运行期与窗口选项裁剪。
    let platform = PlatformRuntime::new();
    let runtime_report = platform.report(Backdrop::Vibrancy { dark: false });
    let window_options = platform.prepare_window_options(
        "markdown-studio",
        WindowOptions::new("Apex Markdown Studio", WINDOW_WIDTH, WINDOW_HEIGHT),
        None,
    );

    // 2. 多标签工作区、导航守卫、命令面板与双语切换。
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
    anyhow::ensure!(
        nav.back() == GuardOutcome::Continue,
        "navigator back failed"
    );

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

    // 3. Rope 编辑器与流式 Markdown 解析 + 链接安全消毒。
    let sample_md = "# Apex Studio\n\n- Retained GPU & Software Scene\n- [Safe Link](https://apex.dev)\n- [Blocked](javascript:alert(1))";
    let editor = EditorState::new(sample_md);
    let mut stream = StreamParser::new();
    let _ = stream.append(&editor.doc().to_string_owned());
    let block_count = stream.blocks().len();
    let heading_preview = match stream.blocks().first() {
        Some(Block::Heading { level, .. }) => format!("H{level} · {block_count} blocks"),
        _ => format!("{block_count} blocks"),
    };

    let md_model = MarkdownViewModel::parse(sample_md);
    let find_model = FindModel::default().with_query("Apex");
    let title = i18n.tr("title").to_owned();
    let preview_label = i18n.tr("preview").to_owned();
    let doc_text = editor.doc().to_string_owned();
    let tab_count = ws.tab_count();
    let cmd_hits = cmds.search("markdown").len();

    let graph = Reactive::default();
    let save_clicks = graph.signal(0u32);
    let active_match = graph.signal(0usize);
    let last_link = graph.signal(String::new());
    let host = ViewHost::new(graph, move || {
        let cfg = UiConfig::default();
        let save_sig = save_clicks.clone();
        let prev_sig = active_match.clone();
        let next_sig = active_match.clone();
        let rep_sig = save_clicks.clone();
        let link_sig = last_link.clone();
        Element::column([
            Element::row([
                Element::text(format!("{title} ({tab_count} tabs)"))
                    .font_size(20.0)
                    .foreground_token(ColorToken::Action),
                button_view(
                    "Save",
                    Variant::Primary,
                    WidgetSize::Sm,
                    BaseState::new(),
                    &cfg,
                    move || {
                        save_sig.update(|c| *c = c.saturating_add(1));
                    },
                ),
            ])
            .gap(12.0),
            find_bar_view(
                &find_model,
                &cfg,
                move || {
                    prev_sig.update(|idx| *idx = idx.saturating_sub(1));
                },
                move || {
                    next_sig.update(|idx| *idx = idx.saturating_add(1));
                },
                move || {
                    rep_sig.update(|c| *c = c.saturating_add(1));
                },
            ),
            Element::row([
                Element::column([
                    Element::text("Editor Buffer").foreground_token(ColorToken::Text),
                    Element::text(doc_text.clone())
                        .padding(10.0)
                        .background_token(ColorToken::Surface),
                ])
                .width(420.0)
                .gap(6.0),
                Element::column([
                    Element::text(format!("{preview_label} ({heading_preview})"))
                        .foreground_token(ColorToken::Text),
                    markdown_view(&md_model, &cfg, move |url| {
                        link_sig.set(url.to_owned());
                    }),
                ])
                .width(420.0)
                .gap(6.0),
            ])
            .gap(16.0),
        ])
        .padding(16.0)
        .gap(12.0)
    });

    if headless {
        let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
        let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 252));
        let mut host = host;
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        anyhow::ensure!(window.render()?, "first headless frame must render");
        anyhow::ensure!(!window.render()?, "idle frame must not repaint");
        let non_bg = window
            .pixels()
            .iter()
            .filter(|&&p| p != Color::rgb(245, 248, 252).rgb32())
            .count();
        anyhow::ensure!(
            non_bg > 0,
            "rendered studio frame must have visible content"
        );
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let json = format!(
            "{{\"app\":\"markdown-studio\",\"mode\":\"headless\",\"passed\":true,\"os\":\"{}\",\"arch\":\"{}\",\"tabs\":{},\"blocks\":{},\"command_hits\":{},\"screens\":{},\"non_bg_pixels\":{},\"elapsed_ms\":{elapsed_ms:.3}}}\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            tab_count,
            block_count,
            cmd_hits,
            runtime_report.screen_count(),
            non_bg
        );
        io::stdout().write_all(json.as_bytes())?;
        apex_log::info!(
            target: "apex.app.markdown_studio",
            tabs = tab_count,
            blocks = block_count,
            non_bg = non_bg,
            "markdown-studio headless acceptance passed"
        );
        return Ok(());
    }

    let backend = if software {
        Backend::Software
    } else {
        Backend::Auto
    };
    let _ = run_view(window_options, backend, Color::rgb(245, 248, 252), host)
        .map_err(|err| anyhow::anyhow!("run markdown-studio failed: {err:?}"))?;
    Ok(())
}
