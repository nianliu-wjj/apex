//! Scroll wrapped paragraphs using the same glyph pages on GPU and software.

mod text_scroll_app;

fn main() -> anyhow::Result<()> {
    let _ = apex::log::init(apex::log::Config::new().with_level(apex::log::Level::Info));
    text_scroll_app::run(std::env::args().nth(1).as_deref())
}
