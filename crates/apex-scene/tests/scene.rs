//! Retained identity, clipping and order regression checks.

use apex_core::{Rect, Rgba};
use apex_scene::{Fill, Node, Quad, Scene, SceneChange, SceneError};

#[test]
fn removes_subtrees_without_reusing_stale_identities() -> Result<(), SceneError> {
    let mut scene = Scene::default();
    let a = scene.insert(None, Node::default())?;
    let b = scene.insert(Some(a), Node::default())?;
    let c = scene.insert(Some(b), Node::default())?;
    let first = scene.take_changes();
    assert_eq!(
        first[1],
        SceneChange::Insert {
            id: b,
            parent: Some(a)
        }
    );
    scene.remove(a)?;
    assert_eq!(
        scene.take_changes(),
        [
            SceneChange::Remove(c),
            SceneChange::Remove(b),
            SceneChange::Remove(a)
        ]
    );
    let new = scene.insert(None, Node::default())?;
    assert_ne!(new, a);
    assert_eq!(
        scene.insert(Some(a), Node::default()),
        Err(SceneError::Missing(a))
    );
    assert!(scene.get(c).is_none());
    scene.update(new, Node::default())?;
    assert_eq!(scene.take_changes().len(), 1);
    assert!(scene.take_changes().is_empty());
    Ok(())
}

#[test]
fn paint_order_keeps_siblings_stable_and_intersects_inherited_clips()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let bounds = Rect::from_xywh(0., 0., 10., 10.).ok_or("test bounds")?;
    let child_clip = Rect::from_xywh(4., 2., 10., 10.).ok_or("child clip")?;
    let outside_clip = Rect::from_xywh(40., 0., 10., 10.).ok_or("outside clip")?;
    let draw = Some(Quad::new(bounds, Fill::Solid(Rgba::default())).into());
    let root = scene.insert(
        None,
        Node {
            clip: Some(bounds),
            ..Node::default()
        },
    )?;
    let high = scene.insert(
        Some(root),
        Node {
            draw: draw.clone(),
            layer: 1,
            ..Node::default()
        },
    )?;
    let first = scene.insert(
        Some(root),
        Node {
            draw: draw.clone(),
            clip: Some(child_clip),
            ..Node::default()
        },
    )?;
    let second = scene.insert(
        Some(root),
        Node {
            draw: draw.clone(),
            ..Node::default()
        },
    )?;
    let hidden = scene.insert(
        Some(root),
        Node {
            clip: Some(outside_clip),
            ..Node::default()
        },
    )?;
    scene.insert(
        Some(hidden),
        Node {
            draw: draw.clone(),
            ..Node::default()
        },
    )?;
    assert_eq!(
        scene
            .paint_items()
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        [first, second, high]
    );
    assert_eq!(
        scene.paint_items()[0].clip,
        Rect::from_edges(4., 2., 10., 10.)
    );
    assert_eq!(
        scene.move_after(root, Some(second), None),
        Err(SceneError::Cycle(root))
    );
    assert_eq!(
        scene.move_after(second, None, Some(high)),
        Err(SceneError::InvalidSibling(high))
    );
    scene.move_after(second, Some(root), None)?;
    assert_eq!(
        scene
            .paint_items()
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        [second, first, high]
    );
    scene.move_after(second, None, Some(root))?;
    assert_eq!(scene.paint_items()[1].clip, None);
    Ok(())
}
