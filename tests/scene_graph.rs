//! Failed tree mutations preserve the scene and generational identities.

extern crate apex as apex_base;
use apex_base::core::NodeId;
use apex_base::scene::{Node, Scene, SceneError};

#[test]
fn rejected_mutations_are_atomic_and_removed_id_cannot_alias_replacement() -> Result<(), SceneError>
{
    let mut scene = Scene::default();
    let a = scene.insert(None, Node::default())?;
    let b = scene.insert(Some(a), Node::default())?;
    let c = scene.insert(None, Node::default())?;
    scene.take_changes();
    let revision = scene.revision();
    assert!(matches!(
        scene.insert(Some(NodeId::default()), Node::default()),
        Err(SceneError::Missing(_))
    ));
    assert!(matches!(
        scene.move_after(a, Some(b), None),
        Err(SceneError::Cycle(_))
    ));
    assert!(matches!(
        scene.move_after(a, None, Some(a)),
        Err(SceneError::InvalidSibling(_))
    ));
    assert!(matches!(
        scene.move_after(a, None, Some(b)),
        Err(SceneError::InvalidSibling(_))
    ));
    assert!(matches!(
        scene.reorder_children(None, &[a, a]),
        Err(SceneError::InvalidOrder)
    ));
    assert!(matches!(
        scene.update(NodeId::default(), Node::default()),
        Err(SceneError::Missing(_))
    ));
    assert_eq!(scene.revision(), revision);
    assert!(scene.take_changes().is_empty());
    scene.move_after(a, None, None)?;
    scene.reorder_children(None, &[a, c])?;
    scene.update(a, Node::default())?;
    assert_eq!(scene.revision(), revision);
    scene.remove(a)?;
    assert!(scene.get(b).is_none());
    assert!(matches!(scene.remove(a), Err(SceneError::Missing(_))));
    let replacement = scene.insert(None, Node::default())?;
    assert_ne!(replacement, a);
    assert!(scene.get(a).is_none());
    Ok(())
}

#[test]
fn stacking_scope_keeps_local_layers_atomic_in_all_painter_entries()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_base::core::{Color, Rect};
    use apex_base::scene::{Fill, PaintScratch, Quad};
    let mut scene = Scene::default();
    let bounds = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("bounds")?;
    let paint = |layer| {
        Node::default().with_layer(layer).with_draw(Some(
            Quad::new(bounds, Fill::Solid(Color::rgb(0, 0, 0).into())).into(),
        ))
    };
    let before = scene.insert(None, paint(10))?;
    let scope = scene.insert(
        None,
        Node::default()
            .with_layer(10)
            .with_stacking_scope(true)
            .with_clip(Some(bounds)),
    )?;
    let high = scene.insert(Some(scope), paint(1000))?;
    let low = scene.insert(Some(scope), paint(-1000))?;
    let nested = scene.insert(
        Some(scope),
        Node::default().with_layer(4).with_stacking_scope(true),
    )?;
    let nested_high = scene.insert(Some(nested), paint(2000))?;
    let middle = scene.insert(Some(scope), paint(5))?;
    let after = scene.insert(None, paint(10))?;
    let external_high = scene.insert(None, paint(11))?;
    let ids = |items: &[apex_base::scene::PaintItem]| {
        items.iter().map(|item| *item.id()).collect::<Vec<_>>()
    };
    let expected = vec![before, low, nested_high, middle, high, after, external_high];
    assert_eq!(ids(&scene.paint_items()), expected);
    let mut items = Vec::new();
    let mut scratch = PaintScratch::with_capacity(16);
    scene.collect_paint_items_with_scratch(&mut items, &mut scratch);
    assert_eq!(ids(&items), expected);
    assert_eq!(scene.collect_paint_items_culled(bounds, &mut items), 0);
    assert_eq!(ids(&items), expected);
    scene.clear_damage();
    scene.update(
        scope,
        Node::default()
            .with_layer(-2)
            .with_stacking_scope(true)
            .with_clip(Some(bounds)),
    )?;
    assert!(scene.damage().is_full_redraw());
    assert_eq!(
        ids(&scene.paint_items()),
        vec![low, nested_high, middle, high, before, after, external_high]
    );
    scene.update(scope, Node::default())?;
    assert_eq!(
        ids(&scene.paint_items()),
        vec![low, nested_high, middle, before, after, external_high, high]
    );
    scene.remove(scope)?;
    assert_eq!(
        ids(&scene.paint_items()),
        vec![before, after, external_high]
    );
    Ok(())
}

#[test]
fn inherited_layer_update_without_parent_draw_damages_descendants()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_base::core::{Color, Rect};
    use apex_base::scene::{BlendMode, Fill, LayerSpec, PaintScratch, Quad};
    let mut scene = Scene::default();
    let parent = scene.insert(None, Node::default())?;
    let bounds = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("bounds")?;
    scene.insert(
        Some(parent),
        Node::default().with_draw(Some(
            Quad::new(bounds, Fill::Solid(Color::rgb(100, 50, 20).into())).into(),
        )),
    )?;
    let descriptor = Node::default().with_layer_spec(Some(
        LayerSpec::new()
            .with_opacity(0.5)
            .with_blend(BlendMode::Multiply),
    ));
    scene.clear_damage();
    scene.update(parent, descriptor.clone())?;
    assert!(scene.damage().is_full_redraw());
    let expected = scene.paint_items();
    assert_eq!(expected.len(), 1);
    assert_eq!(expected[0].layer_spec().ok_or("layer")?.opacity(), 0.5);
    assert_eq!(
        expected[0].layer_spec().ok_or("layer")?.blend(),
        BlendMode::Multiply
    );
    let mut items = Vec::new();
    let mut scratch = PaintScratch::with_capacity(8);
    scene.collect_paint_items_with_scratch(&mut items, &mut scratch);
    assert_eq!(items, expected);
    scene.collect_paint_items_culled(bounds, &mut items);
    assert_eq!(items, expected);
    scene.clear_damage();
    let revision = scene.revision();
    scene.update(parent, descriptor)?;
    assert_eq!(scene.revision(), revision);
    assert!(!scene.damage().is_full_redraw());
    Ok(())
}
