//! Integration tests for remaining `docs/components.md` widgets and `ToastState`/`toast_host`
//! (`docs/IMPLEMENTATION.md` §6.8).

use std::cell::Cell;
use std::rc::Rc;

use apex_components::widgets::{
    ToastState, Variant, backdrop, breadcrumb, chip, divider, key_value, list_item, pagination,
    toast_host, toolbar,
};
use apex_components::{Element, Ui, UiConfig};
use apex_core::{Color, PhysicalSize, Rgba};
use apex_scene::Scene;
use apex_text::TextSystem;

#[test]
fn catalog_extra_widgets_and_toast_host_build_and_interact()
-> Result<(), Box<dyn std::error::Error>> {
    let config = UiConfig::default();
    let picked_crumb = Rc::new(Cell::new(None));
    let picked_page = Rc::new(Cell::new(0usize));

    let mut toasts = ToastState::new(3);
    let t1 = toasts.push("Saved notes.txt", Variant::Success, 3000);
    let _t2 = toasts.push("Low disk warning", Variant::Warning, 4000);
    assert_eq!(toasts.len(), 2);

    let root = Element::column([
        toolbar(
            [
                chip("Rust", true, &config, || {}),
                chip("GPU", false, &config, || {}),
            ],
            &config,
        ),
        divider(320.0, &config),
        list_item("README.md", "Updated 2 minutes ago", &config),
        key_value("Refresh Rate", "180 Hz", &config),
        breadcrumb(&["Workspace", "crates", "apex-components"], &config, {
            let picked = Rc::clone(&picked_crumb);
            move |idx| picked.set(Some(idx))
        }),
        pagination(2, 5, &config, {
            let picked = Rc::clone(&picked_page);
            move |page| picked.set(page)
        }),
        backdrop(
            Rgba {
                color: Color::rgb(0, 0, 0),
                alpha: 128,
            },
            320.0,
            240.0,
        ),
        toast_host(&toasts, &config),
    ])
    .width(400.0)
    .height(480.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 400,
            height: 480,
        },
        1.0,
    )?;
    assert!(scene.revision() > 0);

    // Toast queue dismissal & TTL expiry.
    assert!(toasts.dismiss(t1));
    assert_eq!(toasts.len(), 1);
    toasts.tick(4500);
    assert!(toasts.is_empty());

    // Capacity cap evicts oldest toast cleanly.
    for i in 0..5 {
        let _ = toasts.push(format!("msg-{i}"), Variant::Primary, 1000);
    }
    assert_eq!(toasts.len(), 3);
    assert_eq!(toasts.items()[0].message(), "msg-2");
    Ok(())
}
