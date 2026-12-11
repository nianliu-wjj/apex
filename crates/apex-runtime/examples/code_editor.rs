//! A native editable Rust view. Try removing the opening `/*` and then undoing.

use std::{cell::RefCell, path::Path, rc::Rc};

use anyhow::Context;
use apex_runtime::{
    Backend, Color, Element, Reactive, ViewHost, WindowOptions, run_view,
    widgets::{CodeEditor, LargeCodeEditor},
};

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let backend = if args.iter().any(|arg| arg == "--software") {
        Backend::Software
    } else if args.iter().any(|arg| arg == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    let graph = Reactive::default();
    let (height, host) = if let Some(index) = args.iter().position(|arg| arg == "--file") {
        let path = Path::new(args.get(index + 1).context("--file requires a path")?);
        (278, disk_host(graph, LargeCodeEditor::open_rust(path)?))
    } else {
        let source = format!(
            "/* Editing the opener recolors the next line.\nlet hidden = 77; */\n\
             fn main() {{\n    let name = \"Apex\";\n    let frames = 165;\n}}\n{}",
            "// Scroll to see more highlighted lines.\n".repeat(30),
        );
        let editor = CodeEditor::new_rust(&source);
        (
            242,
            ViewHost::new(graph, move || {
                editor.view("Rust source", false).height(242.0)
            }),
        )
    };
    let title = format!("Apex Rust editor/{}", std::process::id());
    let stats = run_view(
        WindowOptions::new(title, 530, height),
        backend,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(stats.frames() > 0, "no frames presented");
    anyhow::ensure!(
        backend == Backend::Auto || (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
        "the requested renderer did not present frames",
    );
    Ok(())
}

fn disk_host(graph: Reactive, editor: LargeCodeEditor) -> ViewHost {
    let editor = Rc::new(RefCell::new(editor));
    let status = graph.signal((0u64, String::from("Next page (edits stay in memory)")));
    ViewHost::new(graph, move || {
        let (generation, caption) = status.get();
        let page = editor
            .borrow()
            .page()
            .view("Disk-backed Rust page", false)
            .height(242.0)
            .key(generation.to_string());
        let (editor, status) = (editor.clone(), status.clone());
        Element::column([
            page,
            Element::button(caption, move || {
                let mut editor = editor.borrow_mut();
                match editor.advance() {
                    Ok(true) => status.set((
                        generation + 1,
                        format!("Next page (current byte: {})", editor.page_start()),
                    )),
                    Ok(false) => status.set((
                        generation,
                        String::from("End of file (edits stay in memory)"),
                    )),
                    Err(error) => status.set((generation, format!("Page not changed: {error}"))),
                }
            })
            .height(36.0),
        ])
    })
}
