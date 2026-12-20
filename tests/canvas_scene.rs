//! Painter order and full undo/redo transaction lifecycle.

extern crate apex as apex_base;
use apex_base::canvas::{CanvasScene, PaintStyle, Path, PathPoint, Transform2D};
use apex_base::core::Color;

#[test]
fn remove_undo_redo_preserve_ids_order_and_history() {
    let mut scene = CanvasScene::new();
    assert_eq!(scene.generation(), 0);
    assert!(!scene.undo());
    assert!(!scene.redo());
    let style = PaintStyle::fill(Color::rgb(1, 2, 3).into());
    let a = scene.add_node(
        "a",
        Path::rect(0.0, 0.0, 10.0, 10.0),
        style,
        Transform2D::default(),
    );
    let b = scene.add_node(
        "b",
        Path::rect(0.0, 0.0, 10.0, 10.0),
        style,
        Transform2D::translate(5.0, 0.0),
    );
    assert!(b.raw() > a.raw());
    assert_eq!(scene.nodes()[0].id(), a);
    assert_eq!(scene.nodes()[0].style(), style);
    assert_eq!(scene.nodes()[0].transform(), Transform2D::IDENTITY);
    assert_eq!(scene.hit_test(PathPoint::new(6.0, 1.0)), Some(b));
    assert!(scene.remove_node(a));
    let generation = scene.generation();
    assert!(!scene.remove_node(a));
    assert_eq!(scene.generation(), generation);
    assert!(scene.undo());
    assert_eq!(
        scene.nodes().iter().map(|n| n.id()).collect::<Vec<_>>(),
        [a, b]
    );
    assert!(scene.redo());
    assert_eq!(
        scene.nodes().iter().map(|n| n.id()).collect::<Vec<_>>(),
        [b]
    );
    assert!(!scene.redo());
    assert!(scene.undo());
    scene.add_node("c", Path::new(), style, Transform2D::IDENTITY);
    assert!(!scene.redo());
    assert_eq!(scene.hit_test(PathPoint::new(100.0, 100.0)), None);
}
