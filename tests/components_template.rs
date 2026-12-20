//! A typed template keeps keyed siblings intact across list and branch changes.

use anyhow::Context;
use apex::components::{Element, Ui, style, view as template};
use apex::core::Color;
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn mixed_template_preserves_keys_and_rust_scope() -> anyhow::Result<()> {
    let render = |rows: [&'static str; 2], show_hint: bool| {
        let __apex_items = "The end";
        let surface = Color::rgb(225, 235, 250);
        template! {
            Column(styled: style! { background: surface.into(); gap: 8; }) {
                Text(key: "heading") { "Results" }
                if show_hint {
                    Text(key: "hint") { "Drag to reorder" }
                } else {
                    Text(key: "empty-hint") { "No hint" }
                }
                for label in rows {
                    Text(key: label) { { label } }
                }
                { Element::text(__apex_items).key("footer") }
            }
        }
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, render(["alpha", "beta"], true))?;
    let root = ui.view().context("no root element")?;
    let before = ui.children(root).context("no template children")?.to_vec();
    let [heading, hint, alpha, beta, footer] = before.as_slice() else {
        anyhow::bail!("expected heading, hint, rows and footer");
    };
    assert_eq!(ui.label(*hint), Some("Drag to reorder"));
    assert_eq!(ui.label(*footer), Some("The end"));
    ui.set_view(&mut scene, render(["beta", "alpha"], false))?;
    let after = ui.children(root).context("no updated children")?;
    let [new_heading, empty_hint, new_beta, new_alpha, new_footer] = after else {
        anyhow::bail!("expected the alternate branch and retained rows");
    };
    assert_eq!(
        (new_heading, new_alpha, new_beta, new_footer),
        (heading, alpha, beta, footer)
    );
    assert_eq!(ui.label(*empty_hint), Some("No hint"));
    assert!(scene.get(*hint).is_none());
    Ok(())
}
