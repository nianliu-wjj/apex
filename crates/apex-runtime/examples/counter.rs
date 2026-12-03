//! A reactive counter running on the retained desktop view host.

use apex_runtime::{Backend, Color, Reactive, ViewHost, WindowOptions, run_view, style, view};

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_ansi(false).init();
    let graph = Reactive::default();
    let count = graph.signal(0_u64);
    let view = ViewHost::new(graph, move || {
        let increment = count.clone();
        view! {
            Column(styled: style! { padding: 24; gap: 12; }) {
                Text { { format!("Count: {}", count.get()) } }
                Button(on_click: move || {
                    increment.update(|value| *value = value.saturating_add(1));
                    tracing::info!(count = increment.get(), "Counter updated");
                }) { "Increment" }
            }
        }
    });
    let backend = if std::env::args().any(|argument| argument == "--software") {
        Backend::Software
    } else {
        Backend::Auto
    };
    let stats = run_view(
        WindowOptions::new("Apex counter", 300, 140),
        backend,
        Color::rgb(245, 248, 252),
        view,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    tracing::info!(?stats, "Counter closed");
    Ok(())
}
