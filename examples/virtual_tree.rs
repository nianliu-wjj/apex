//! Explore a tree with 100,000 source records without mounting collapsed or offscreen items.

use apex::runtime::{
    Backend, Color, Element, Reactive, TreeEntry, ViewHost, VirtualTree, WindowOptions, run_view,
};

fn main() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let mut entries = Vec::new();
    for folder in 0..100 {
        entries.push(TreeEntry::new(
            format!("d{folder}"),
            format!("Folder {folder}"),
            0,
        ));
        for file in 0..999 {
            let name = format!("Report {folder}-{file:03}.txt");
            entries.push(TreeEntry::new(name.clone(), name, 1));
        }
    }
    let tree = VirtualTree::new(&graph, entries)?;
    let host = ViewHost::new(graph, move || {
        let tree = tree.clone();
        Element::component(move |_| {
            Ok(Element::column([
                Element::text("Tab to the tree. Arrow keys navigate; click a folder to expand it.")
                    .font_size(13.0),
                tree.view(24.0)?.height(312.0),
                Element::button("After the tree", || {}),
            ])
            .padding(10.0)
            .gap(8.0))
        })
    });
    let backend = if std::env::args().any(|argument| argument == "--software") {
        Backend::Software
    } else if std::env::args().any(|argument| argument == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex virtual tree", 530, 402),
        backend,
        Color::rgb(238, 242, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
