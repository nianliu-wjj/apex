use apex::components::{Element, Ui};
use apex::core::{PhysicalSize, Rect};
use apex::inspector::{Inspector, SceneSnapshot};
use apex::runtime::FrameStats;
use apex::scene::Scene;
use apex::text::TextSystem;

pub fn snapshot(
    inspector: &Inspector,
    view: Option<Element>,
) -> Result<SceneSnapshot, Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    if let Some(view) = view {
        ui.set_view(&mut scene, view)?;
        ui.sync(&mut scene, PhysicalSize::new(64, 64), 1.0)?;
    }
    Ok(inspector.capture(
        &ui,
        &scene,
        FrameStats::default(),
        Rect::from_xywh(0.0, 0.0, 64.0, 64.0).ok_or("viewport")?,
    ))
}
