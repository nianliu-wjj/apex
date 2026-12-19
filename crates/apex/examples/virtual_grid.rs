//! Browse a two-dimensional virtual grid with a billion logical cells.

use apex::runtime::{Backend, Color, Element, Reactive, ViewHost, WindowOptions, run_view};

fn main() -> anyhow::Result<()> {
    let host = ViewHost::new(Reactive::default(), || {
        Element::component(|_| {
            let grid = Element::virtual_grid(100_000, 10_000, 28.0, 116.0, |row, col| {
                let shade = if (row + col) % 2 == 0 { 233 } else { 248 };
                Element::text(format!("{} / {}", row + 1, col + 1))
                    .padding(4.0)
                    .background(Color::rgb(shade, shade, 255).into())
            })?
            .height(308.0);
            Ok(Element::column([
                Element::text("Tab to the grid; use the arrow keys or scroll in either direction."),
                grid,
            ])
            .padding(12.0)
            .gap(10.0))
        })
    });
    let backend = if std::env::args().any(|arg| arg == "--software") {
        Backend::Software
    } else if std::env::args().any(|arg| arg == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex virtual grid", 540, 380),
        backend,
        Color::rgb(250, 250, 255),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
