//! A native window, a headless smoke run, and a ten-second desktop idle check.

mod hello_app;

fn main() -> anyhow::Result<()> {
    let _ = apex_log::init(apex_log::Config::new().with_level(apex_log::Level::Info));
    let result = hello_app::run(std::env::args().skip(1));
    apex_log::flush();
    result
}
