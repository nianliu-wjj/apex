//! A reactive counter running on the retained desktop view host.

use apex_runtime::{
    Backend, Color, Cx, Element, Reactive, UiError, ViewHost, WindowOptions, component, run_view,
    style, view,
};

#[component]
fn Counter(mut cx: Cx<'_>) -> Result<Element, UiError> {
    let count = cx.use_signal(0_u64)?;
    let doubled = cx.use_computed({
        let count = count.clone();
        move || count.get().saturating_mul(2)
    })?;
    let label = format!("Count: {} (double: {})", count.get(), doubled.get()?);
    Ok(view! {
        Column(styled: style! { padding: 24; gap: 12; }) {
            Text { { label } }
            Button(on_click: move || {
                count.update(|value| *value = value.saturating_add(1));
                tracing::info!(count = count.get(), "Counter updated");
            }) { "Increment" }
        }
    })
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_ansi(false).init();
    let backend = if std::env::args().any(|argument| argument == "--software") {
        Backend::Software
    } else {
        Backend::Auto
    };
    let stats = run_view(
        WindowOptions::new("Apex counter", 300, 140),
        backend,
        Color::rgb(245, 248, 252),
        ViewHost::new(Reactive::default(), Counter),
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    tracing::info!(?stats, "Counter closed");
    Ok(())
}
