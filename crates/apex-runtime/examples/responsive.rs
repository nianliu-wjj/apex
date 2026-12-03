//! Resize a retained grid between one and two columns.

mod responsive_app;

fn main() -> anyhow::Result<()> {
    responsive_app::run(std::env::args().nth(1).as_deref())
}
