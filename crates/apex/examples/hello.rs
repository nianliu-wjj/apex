//! A native window, a headless smoke run, and a ten-second desktop idle check.

mod hello_app;

fn main() -> anyhow::Result<()> {
    let _ = apex::log::init(apex::log::Config::new().with_level(apex::log::Level::Info));
    let result = hello_app::run(std::env::args().skip(1));
    apex::log::flush();
    result
}
