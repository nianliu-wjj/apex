//! Scroll wrapped paragraphs using the same glyph pages on GPU and software.

mod text_scroll_app;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .map_err(|error| anyhow::anyhow!("Initialize tracing: {error}"))?;
    text_scroll_app::run(std::env::args().nth(1).as_deref())
}
