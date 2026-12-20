//! Scroll a virtual list of 100,000 rows without building the whole data set.

use apex::runtime::{Backend, Color, Element, Reactive, ViewHost, WindowOptions, run_view};

fn main() -> anyhow::Result<()> {
    let host = ViewHost::new(Reactive::default(), || {
        Element::component(|_| {
            Ok(Element::column([
                Element::text("Scroll through 100,000 rows"),
                Element::virtual_list_dynamic(100_000, 26.0, |index| {
                    Element::text(format!("Record {:06}", index + 1))
                        .padding(3.0 + (index % 3) as f32 * 4.0)
                        .background(
                            Color::rgb(if index % 2 == 0 { 255 } else { 240 }, 247, 255).into(),
                        )
                })?
                .height(400.0),
            ])
            .padding(16.0)
            .gap(10.0))
        })
    });
    let backend = if std::env::args().any(|argument| argument == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex virtual list", 480, 480),
        backend,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
