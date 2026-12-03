//! One hundred retained gradient cards with SDF shadows.

mod static_cards_app;

use tracing::Level;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

fn main() -> anyhow::Result<()> {
    let targets = tracing_subscriber::filter::Targets::new()
        .with_default(Level::WARN)
        .with_targets([
            ("apex_render", Level::INFO),
            ("apex_runtime", Level::INFO),
            ("static_cards", Level::INFO),
        ]);
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(targets)
        .try_init()
        .map_err(|error| anyhow::anyhow!("Initialize tracing: {error}"))?;
    static_cards_app::run(std::env::args().skip(1))
}
