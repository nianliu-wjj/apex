//! A native editable Rust view. Try removing the opening `/*` and then undoing.

use apex_runtime::{
    Backend, Color, Reactive, ViewHost, WindowOptions, run_view, widgets::CodeEditor,
};

fn main() -> anyhow::Result<()> {
    let backend = if std::env::args().any(|arg| arg == "--software") {
        Backend::Software
    } else if std::env::args().any(|arg| arg == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    let source = format!(
        "/* Editing the opener recolors the next line.\nlet hidden = 77; */\n\
         fn main() {{\n    let name = \"Apex\";\n    let frames = 165;\n}}\n{}",
        "// Scroll to see more highlighted lines.\n".repeat(30),
    );
    let editor = CodeEditor::new_rust(&source);
    let title = format!("Apex Rust editor/{}", std::process::id());
    let stats = run_view(
        WindowOptions::new(title, 530, 242),
        backend,
        Color::rgb(235, 241, 248),
        ViewHost::new(Reactive::default(), move || {
            editor.view("Rust source", false).height(242.0)
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(stats.frames() > 0, "no frames presented");
    anyhow::ensure!(
        backend == Backend::Auto || (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
        "the requested renderer did not present frames",
    );
    Ok(())
}
