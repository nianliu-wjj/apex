//! Integration tests for `inspector_overlay`, `inspector_tree`, and `inspector_panels`
//! (`docs/components.md` & `docs/IMPLEMENTATION.md` §6.10).

use apex_components::{Element, Ui};
use apex_core::{PhysicalSize, Rect};
use apex_inspector::{
    FrameProfiler, Inspector, inspector_overlay, inspector_panels, inspector_tree,
};
use apex_runtime::FrameStats;
use apex_scene::Scene;
use apex_text::TextSystem;

#[test]
fn inspector_overlay_tree_and_panels_render_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::text("Title"),
            Element::button("Run", || {}).key("run-btn"),
        ])
        .width(320.0)
        .height(200.0),
    )?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 320,
            height: 200,
        },
        1.0,
    )?;

    let mut profiler = FrameProfiler::new(240, 8.33);
    profiler.record(2.1);
    profiler.record(4.8);
    profiler.record(9.4);

    let inspector = Inspector::new();
    let viewport = Rect::from_xywh(0.0, 0.0, 320.0, 200.0).ok_or("viewport")?;
    let snapshot = inspector.capture(&ui, &scene, FrameStats::default(), viewport);

    let overlay_el = inspector_overlay(&snapshot, &profiler);
    let tree_el = inspector_tree(&snapshot, 16);
    let panels_el = inspector_panels(&snapshot, &profiler, 16);

    for panel in [overlay_el, tree_el, panels_el] {
        let mut panel_scene = Scene::default();
        let mut panel_ui = Ui::new(&mut panel_scene, TextSystem::new())?;
        panel_ui.set_view(&mut panel_scene, panel.width(360.0).height(320.0))?;
        panel_ui.sync(
            &mut panel_scene,
            PhysicalSize {
                width: 360,
                height: 320,
            },
            1.0,
        )?;
        assert!(panel_scene.revision() > 0);
    }
    Ok(())
}
