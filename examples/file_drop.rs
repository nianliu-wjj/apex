//! Accepts an external file drop without opening its contents.

use apex::runtime::{
    Backend, Color, Element, FileDrag, Reactive, ViewHost, WindowOptions, run_view,
};

fn main() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let status = graph.signal(String::from("Drop a file on this window."));
    let host = ViewHost::new(graph, move || {
        let label = status.get();
        let status = status.clone();
        Element::column([Element::text(label)])
            .padding(24.0)
            .on_file_drag(move |event| match event {
                FileDrag::Hovered(_) => status.set(String::from("Release to drop.")),
                FileDrag::Dropped(path) => status.set(format!("Dropped: {}", path.display())),
                FileDrag::Left => status.set(String::from("Drop a file on this window.")),
                _ => {}
            })
    });
    run_view(
        WindowOptions::new("Apex file drop", 520, 180),
        Backend::Software,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
