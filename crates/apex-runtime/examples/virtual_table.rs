//! A scrollable 100,000-row table and a repeatable CPU preparation measurement.

mod virtual_table_app;

fn main() -> anyhow::Result<()> {
    let _ = apex_log::init(apex_log::Config::new().with_level(apex_log::Level::Info));
    let result = match std::env::args().nth(1).as_deref() {
        Some("--measure") => virtual_table_app::measure(),
        Some("--software") => virtual_table_app::run(apex_runtime::Backend::Software),
        Some("--gpu") => virtual_table_app::run(apex_runtime::Backend::Gpu),
        None => virtual_table_app::run(apex_runtime::Backend::Auto),
        Some(argument) => Err(anyhow::anyhow!("Unknown argument: {argument}")),
    };
    apex_log::flush();
    result
}
