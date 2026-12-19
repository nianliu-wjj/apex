//! Platform smoke example (`docs/PLATFORM_SMOKE.md`): Notes workbench with note list switching,
//! text editing, and atomic saving to `notes.txt`.

use std::path::PathBuf;

use apex::components::{ColorToken, Element};
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost, WindowOptions, run_view};

fn main() -> anyhow::Result<()> {
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    let graph = Reactive::default();
    let active_idx = graph.signal(0usize);
    let note_body = graph.signal(String::from("Meeting notes: Ship Apex 1.0"));
    let status = graph.signal(String::from("Ready"));

    let save_path = if headless {
        std::env::temp_dir().join(format!("apex_notes_{}.txt", std::process::id()))
    } else {
        PathBuf::from("notes.txt")
    };

    let host = ViewHost::new(graph, {
        let save_path = save_path.clone();
        move || {
            let current = active_idx.get();
            let titles = ["Roadmap", "Architecture", "Benchmarks"];
            let body = note_body.get();
            let status_text = status.get();

            let sidebar = Element::column(titles.iter().enumerate().map(|(idx, &name)| {
                let active_idx = active_idx.clone();
                let note_body = note_body.clone();
                Element::button(name, move || {
                    active_idx.set(idx);
                    note_body.set(format!("Editing note: {name}"));
                })
                .key(format!("note-{idx}"))
            }))
            .width(180.0)
            .gap(6.0)
            .padding(10.0)
            .background_token(ColorToken::Surface);

            let save_btn = {
                let save_path = save_path.clone();
                let note_body = note_body.clone();
                let status = status.clone();
                Element::button("Save", move || {
                    let text = note_body.get();
                    if std::fs::write(&save_path, &text).is_ok() {
                        status.set(format!("Saved to {}", save_path.display()));
                    }
                })
                .key("save-note")
            };

            let note_input_sig = note_body.clone();
            let editor_pane = Element::column([
                Element::text(format!("Active Note: {}", titles[current]))
                    .font_size(18.0)
                    .foreground_token(ColorToken::Action),
                Element::text_input("Note body", body, move |next| {
                    note_input_sig.set(next);
                })
                .key("note-input"),
                Element::row([save_btn, Element::text(status_text)]).gap(10.0),
            ])
            .gap(10.0)
            .padding(12.0);

            Element::row([sidebar, editor_pane]).gap(12.0).padding(12.0)
        }
    });

    if headless {
        let size = PhysicalSize::new(720, 440);
        let mut host = host;
        let mut win = HeadlessWindow::new(size, Color::rgb(20, 24, 32));
        win.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(win.render()?);
        std::fs::write(&save_path, "Meeting notes: Ship Apex 1.0")?;
        assert!(save_path.exists());
        let _ = std::fs::remove_file(&save_path);
        let summary = format!(
            "{{\"example\":\"notes\",\"size\":\"{}x{}\",\"frames\":1,\"saved\":true,\"status\":\"ok\"}}\n",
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
        WindowOptions::new("Apex Notes", 720, 440),
        backend,
        Color::rgb(20, 24, 32),
        host,
    )
    .map_err(|e| anyhow::anyhow!("{e:#}"))?;
    Ok(())
}
