//! Integration tests for remaining `docs/components.md` widgets and `ToastState`/`toast_host`
//! (`docs/IMPLEMENTATION.md` §6.8).

use std::cell::Cell;
use std::rc::Rc;

use apex::components::widgets::{
    ToastState, Variant, backdrop, breadcrumb, chip, divider, key_value, list_item, pagination,
    toast_host, toolbar,
};
use apex::components::{Element, Ui, UiConfig};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::scene::Scene;
use apex::text::TextSystem;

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
        backdrop(Rgba::new(Color::rgb(0, 0, 0), 128), 320.0, 240.0),
        toast_host(&toasts, &config),
    ])
    .width(400.0)
    .height(480.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(&mut scene, PhysicalSize::new(400, 480), 1.0)?;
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

#[test]
fn command_palette_preserves_command_identity_and_keyboard_order()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::components::widgets::navigation::{CommandItem, command_palette};
    let commands = [
        CommandItem::new("open", "Open"),
        CommandItem::new("save", "Save"),
    ];
    let picked = Rc::new(Cell::new(None));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let choose = Rc::clone(&picked);
    ui.set_view(
        &mut scene,
        command_palette(
            "Search",
            " sAv ",
            &commands,
            |_| {},
            move |i| choose.set(Some(i)),
        ),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(400, 400), 1.0)?;
    assert!(ui.focus_next(false));
    assert!(ui.accepts_text());
    assert!(ui.focus_next(false));
    assert!(ui.activate(ui.focused().ok_or("command focus")?));
    assert_eq!(picked.get(), Some(1));
    assert!(ui.focus_next(false));
    assert!(ui.accepts_text());
    Ok(())
}
