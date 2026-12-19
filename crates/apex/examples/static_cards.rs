//! One hundred retained gradient cards with SDF shadows.

mod static_cards_app;

fn main() -> anyhow::Result<()> {
    let config = apex::log::Config::new()
        .with_level(apex::log::Level::Warn)
        .with_target_filter("apex.render", apex::log::Level::Info)?
        .with_target_filter("apex.example.static_cards", apex::log::Level::Info)?;
    let _ = apex::log::init(config);
    static_cards_app::run(std::env::args().skip(1))
}
