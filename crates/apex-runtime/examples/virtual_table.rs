//! A scrollable 100,000-row table and a repeatable CPU preparation measurement.

mod virtual_table_app;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .try_init()
        .map_err(|error| anyhow::anyhow!("Initialize tracing: {error}"))?;
    match std::env::args().nth(1).as_deref() {
        Some("--measure") => virtual_table_app::measure(),
        Some("--software") => virtual_table_app::run(apex_runtime::Backend::Software),
        None => virtual_table_app::run(apex_runtime::Backend::Auto),
        Some(argument) => anyhow::bail!("Unknown argument: {argument}"),
    }
}
