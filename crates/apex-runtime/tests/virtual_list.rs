//! Windowing, retained identity, clipping, and semantic position of virtual rows.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context as _;
use apex_runtime::accesskit::{Action, ActionData, ActionRequest, Role, ScrollUnit, TreeId};
use apex_runtime::{
    Accessibility, Color, Element, HeadlessWindow, PhysicalSize, Point, Reactive, ViewHost,
};

const SIZE: PhysicalSize = PhysicalSize {
    width: 480,
    height: 270,
};
const COUNT: usize = 100_000;
const HEIGHT: f32 = 24.0;

#[test]
fn fixed_list_mounts_a_bounded_window_and_projects_logical_accessibility_positions()
-> anyhow::Result<()> {
    let builds = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(Reactive::default(), {
        let builds = Rc::clone(&builds);
        move || {
            let builds = Rc::clone(&builds);
            Element::component(move |_| {
                let builds = Rc::clone(&builds);
                Ok(Element::virtual_list(COUNT, HEIGHT, move |index| {
                    builds.set(builds.get() + 1);
                    Element::component(move |_| Element::text(format!("Row {}", index + 1)))
                        .key(index.to_string())
                })?
                .height(120.0))
            })
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    let list = *ui
        .children(ui.view().context("view")?)
        .context("children")?
        .first()
        .context("list")?;
    let rows = ui.children(list).context("mounted rows")?;
    assert_eq!(rows.len(), 9);
    assert_eq!(builds.get(), 9);
    let first = rows[0];
    let next = rows[1];
    let mut bridge = Accessibility::default();
    let initial = bridge.update(ui, "Apex", 1.5).context("initial tree")?;
    let (access, list_node) = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::List)
        .context("list semantics")?;
    assert_eq!(list_node.size_of_set(), Some(COUNT));
    let access = *access;
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.value() == Some("Row 1"))
    );
    assert_eq!(
        initial
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::ListItem)
            .count(),
        5
    );
    assert!(ui.scroll_by(Point { x: 4.0, y: 4.0 }, 24.0));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("scrolled UI")?;
    assert_eq!(
        &ui.children(list).context("reconciled rows")?[..2],
        &[first, next]
    );
    assert!(ui.visible_bounds(first).is_none());
    assert_eq!(
        ui.visible_bounds(next)
            .context("first visible row")?
            .edges()[1],
        0.0
    );
    assert!(bridge.perform(
        ui,
        ActionRequest {
            action: Action::ScrollDown,
            target_tree: TreeId::ROOT,
            target_node: access,
            data: Some(ActionData::ScrollUnit(ScrollUnit::Page))
        }
    ));
    assert_eq!(
        ui.scroll_position(list).context("scroll position")?.0,
        144.0
    );
    assert!(ui.scroll_to(list, 25.0));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("fractional viewport")?;
    let layouts = ui.stats().layouts;
    let built = builds.get();
    assert!(ui.scroll_to(list, 26.0));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("viewport with unchanged window")?;
    assert_eq!(ui.stats().layouts, layouts);
    assert_eq!(builds.get(), built);
    assert!(ui.scroll_to(list, 1.0e9));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui().context("end UI")?;
    let end = bridge.update(ui, "Apex", 1.5).context("scroll delta")?;
    assert!(
        end.nodes
            .iter()
            .any(|(_, node)| node.position_in_set() == Some(COUNT - 1))
    );
    assert!(
        end.nodes
            .iter()
            .any(|(_, node)| node.value() == Some("Row 100000"))
    );
    assert!(ui.children(first).is_none());
    assert!(ui.children(list).context("last rows")?.len() <= 13);
    assert!(builds.get() < 48);
    Ok(())
}
