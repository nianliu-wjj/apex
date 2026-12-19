//! A scrollable list whose keyed rows survive reordering.

use apex::runtime::{Backend, Color, Reactive, ViewHost, WindowOptions, run_view, view};

fn main() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let reverse = graph.signal(false);
    let host = ViewHost::new(graph, move || {
        let reverse_order = reverse.get();
        let toggle = reverse.clone();
        let mut ids: Vec<_> = (1..=60).collect();
        if reverse_order {
            ids.reverse();
        }
        view! {
            Column(padding: 18, gap: 12) {
                Button(on_click: move || toggle.update(|value| *value = !*value)) { "Reverse order" }
                Scroll(height: 220, background: Color::rgb(255, 255, 255).into()) {
                    for id in ids {
                        Text(key: id.to_string(), height: 32, padding: 6) { { format!("Item {id:02}") } }
                    }
                }
            }
        }
    });
    let backend = if std::env::args().any(|argument| argument == "--software") {
        Backend::Software
    } else if std::env::args().any(|argument| argument == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex keyed list", 320, 310),
        backend,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
