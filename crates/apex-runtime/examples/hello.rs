//! A native window, a headless smoke run, and a ten-second desktop idle check.

mod hello_app;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_ansi(false).init();
    hello_app::run(std::env::args().skip(1))
}
