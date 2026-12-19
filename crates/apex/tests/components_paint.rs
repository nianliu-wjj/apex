//! Scale validation, idle rendering and paint-only fixed text/background updates.

use apex::components::{Element, Ui, UiError};
use apex::core::{Color, PhysicalSize};
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn sync_rejects_invalid_scale_and_hidden_viewports_resume_cleanly()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::fixed_text("value", 100.0, 20.0).key("text"),
    )?;
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MIN_POSITIVE] {
        assert!(matches!(
            ui.sync(&mut scene, PhysicalSize::new(200, 100), scale),
            Err(UiError::Scale(_))
        ));
    }
    ui.sync(&mut scene, PhysicalSize::new(0, 0), 1.0)?;
    assert_eq!(ui.viewport_bounds(), None);
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 2.0)?;
    assert!(ui.viewport_bounds().is_some());
    let revision = scene.revision();
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 2.0)?;
    assert_eq!(scene.revision(), revision);
    let id = ui.find_by_key("text").ok_or("text")?;
    let bounds = ui.bounds(id);
    assert!(ui.set_fixed_text(id, "next")?);
    assert!(!ui.set_fixed_text(id, "next")?);
    assert!(ui.set_background(id, Color::rgb(1, 2, 3).into()));
    assert!(!ui.set_background(id, Color::rgb(1, 2, 3).into()));
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 2.0)?;
    assert_eq!(ui.bounds(id), bounds);
    assert_eq!(ui.label(id), Some("next"));
    assert!(scene.revision() > revision);
    Ok(())
}
