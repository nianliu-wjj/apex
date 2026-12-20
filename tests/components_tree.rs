//! Retained identities and viewport scrolling expose bounded, stable state.

use apex::components::{Element, Material, ScrollStep, Ui};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn visual_updates_reject_invalid_transforms_and_stale_identities()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::fixed_text("fixed", 100.0, 20.0)
                .key("fixed")
                .material(Material::Acrylic),
            Element::text("normal").key("normal"),
        ]),
    )?;
    let fixed = ui.find_by_key("fixed").ok_or("fixed")?;
    let normal = ui.find_by_key("normal").ok_or("normal")?;
    assert_eq!(ui.bounds(fixed), None);
    assert_eq!(ui.viewport_bounds(), None);
    assert!(!ui.set_fixed_text(normal, "new")?);
    assert!(!ui.set_fixed_text(fixed, "fixed")?);
    assert!(ui.set_fixed_text(fixed, "new")?);
    assert_eq!(ui.label(fixed), Some("new"));
    assert!(
        ui.set_fixed_text(fixed, "a".repeat(apex::text::MAX_TEXT_BYTES + 1))
            .is_err()
    );
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    let before = ui.bounds(fixed).ok_or("fixed bounds")?;
    assert!(!ui.set_visual_translation(fixed, [f32::NAN, 0.0]));
    assert!(!ui.set_visual_translation(fixed, [0.0, f32::INFINITY]));
    assert!(ui.set_visual_translation(fixed, [10.0, 5.0]));
    assert!(!ui.set_visual_translation(fixed, [10.0, 5.0]));
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    let after = ui.bounds(fixed).ok_or("translated bounds")?;
    assert_eq!(after.edges()[0], before.edges()[0] + 10.0);
    assert_eq!(after.edges()[1], before.edges()[1] + 5.0);
    let color = Rgba::new(Color::rgb(1, 2, 3), 255);
    assert!(ui.set_background(fixed, color));
    assert!(!ui.set_background(fixed, color));
    ui.set_view(&mut scene, Element::text("replacement"))?;
    assert_eq!(ui.children(fixed), None);
    assert_eq!(ui.role(fixed), None);
    assert_eq!(ui.is_disabled(fixed), None);
    assert_eq!(ui.label(fixed), None);
    assert_eq!(ui.bounds(fixed), None);
    assert!(!ui.set_visual_translation(fixed, [0.0; 2]));
    assert!(!ui.set_background(fixed, color));
    assert!(!ui.set_fixed_text(fixed, "stale")?);
    assert_eq!(ui.find_by_key("fixed"), None);
    Ok(())
}

#[test]
fn grid_scroll_steps_use_visible_extent_and_reject_invalid_offsets()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::virtual_grid(20, 20, 20.0, 20.0, |_, _| Element::text("cell"))?
            .width(100.0)
            .height(100.0)
            .scrollbar(true)
            .key("grid"),
    )?;
    let grid = ui.find_by_key("grid").ok_or("grid")?;
    assert!(!ui.scroll_step(grid, ScrollStep::PageDown));
    assert_eq!(ui.scrollbar_geometry(grid), None);
    ui.sync(&mut scene, PhysicalSize::new(100, 100), 1.0)?;
    assert!(ui.scrollbar_geometry(grid).is_some());
    for offset in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!ui.scroll_to(grid, offset));
        assert!(!ui.scroll_to_x(grid, offset));
    }
    assert!(ui.scroll_step(grid, ScrollStep::Down));
    assert_eq!(ui.scroll_position(grid).map(|value| value.0), Some(36.0));
    assert!(ui.scroll_step(grid, ScrollStep::Up));
    assert!(ui.scroll_step(grid, ScrollStep::PageDown));
    assert_eq!(ui.scroll_position(grid).map(|value| value.0), Some(100.0));
    assert!(ui.scroll_step(grid, ScrollStep::PageUp));
    assert!(ui.scroll_step(grid, ScrollStep::Right));
    assert_eq!(ui.scroll_x_position(grid).map(|value| value.0), Some(36.0));
    assert!(ui.scroll_step(grid, ScrollStep::Left));
    assert!(ui.scroll_step(grid, ScrollStep::PageRight));
    assert_eq!(ui.scroll_x_position(grid).map(|value| value.0), Some(100.0));
    assert!(ui.scroll_step(grid, ScrollStep::PageLeft));
    assert!(ui.scroll_step(grid, ScrollStep::End));
    assert_eq!(ui.scroll_position(grid), Some((300.0, 300.0)));
    assert!(!ui.scroll_step(grid, ScrollStep::Down));
    assert!(ui.scroll_step(grid, ScrollStep::Start));
    assert!(!ui.scroll_step(grid, ScrollStep::Up));
    Ok(())
}
