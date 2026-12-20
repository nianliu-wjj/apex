//! Unmounted queries and pre-order traversal of a nested mounted view.

use apex::components::{Element, Role, Ui};
use apex::core::{NodeId, PhysicalSize, Point};
use apex::scene::Scene;
use apex_test::SceneQuery;

#[test]
fn unmounted_queries_return_empty_and_missing_nodes() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, Default::default())?;
    let query = SceneQuery::new(&ui, &scene);
    assert!(query.all_nodes().is_empty());
    assert_eq!(query.find_by_label("missing"), None);
    assert_eq!(query.find_by_role(Role::Button), None);
    assert_eq!(query.bounds(NodeId::default()), None);
    assert_eq!(query.role(NodeId::default()), None);
    assert_eq!(query.hit_test(Point::ZERO), None);
    assert_eq!(query.paint_item_count(), 0);
    ui.set_view(
        &mut scene,
        Element::column([
            Element::button("first", || {}),
            Element::column([Element::button("second", || {})]),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 200), 1.0)?;
    let query = SceneQuery::new(&ui, &scene);
    assert_eq!(query.all_nodes().len(), 4);
    let first = query.find_by_label("first").ok_or("first")?;
    assert_eq!(query.find_by_role(Role::Button), Some(first));
    assert_eq!(query.all_nodes()[1], first);
    assert_eq!(
        query.all_nodes()[3],
        query.find_by_label("second").ok_or("second")?
    );
    assert!(query.paint_item_count() > 0);
    Ok(())
}
