//! Retained identity, clipping and order regression checks.

extern crate apex as apex_base;
use apex_base::core::{Rect, Rgba};
use apex_base::scene::{Fill, Node, Quad, Scene, SceneChange, SceneError};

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
    let root = scene.insert(None, Node::default().with_clip(Some(bounds)))?;
    let high = scene.insert(
        Some(root),
        Node::default().with_draw(draw.clone()).with_layer(1),
    )?;
    let first = scene.insert(
        Some(root),
        Node::default()
            .with_draw(draw.clone())
            .with_clip(Some(child_clip)),
    )?;
    let second = scene.insert(Some(root), Node::default().with_draw(draw.clone()))?;
    let hidden = scene.insert(Some(root), Node::default().with_clip(Some(outside_clip)))?;
    scene.insert(Some(hidden), Node::default().with_draw(draw.clone()))?;
    assert_eq!(
        scene
            .paint_items()
            .iter()
            .map(|item| *item.id())
            .collect::<Vec<_>>(),
        [first, second, high]
    );
    assert_eq!(
        *scene.paint_items()[0].clip(),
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
            .map(|item| *item.id())
            .collect::<Vec<_>>(),
        [second, first, high]
    );
    scene.move_after(second, None, Some(root))?;
    assert_eq!(*scene.paint_items()[1].clip(), None);
    Ok(())
}

#[test]
fn damage_tracker_tile_alignment_and_concave_path_triangulation_work()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_base::core::{Color, Point};
    use apex_base::scene::{DamageTracker, DirtyFlags, PathPrim, PathStroke, Primitive};

    // 1. 16x16 瓦片对齐 + 3σ 阴影外扩 + 3 矩形预算（超预算合并为保守包围盒）。
    let mut damage = DamageTracker::default();
    let r1 = Rect::from_xywh(5.0, 7.0, 10.0, 10.0).ok_or("r1")?;
    damage.record_change(None, Some(r1), 2.0);
    assert!(!damage.is_full_redraw());
    assert_eq!(damage.rects().len(), 1);
    let edges = damage.rects()[0].edges();
    // 对齐至 16px 瓦片边界。
    assert_eq!(edges[0] % 16.0, 0.0);
    assert_eq!(edges[1] % 16.0, 0.0);
    assert_eq!(edges[2] % 16.0, 0.0);
    assert_eq!(edges[3] % 16.0, 0.0);

    for i in 1..=4 {
        let far = Rect::from_xywh(i as f32 * 100.0, 0.0, 10.0, 10.0).ok_or("far")?;
        damage.record_change(None, Some(far), 0.0);
    }
    assert!(!damage.is_full_redraw());
    // 第 4 个远处矩形触发 3 矩形预算溢出：前 3 个合并为保守包围盒，第 5 个追加为第 2 个矩形。
    assert_eq!(damage.rects().len(), 2);
    assert_eq!(damage.rects()[0].edges(), [-16.0, 0.0, 320.0, 32.0]);
    assert_eq!(damage.rects()[1].edges(), [400.0, 0.0, 416.0, 16.0]);

    // DirtyFlags 位操作验证。
    let flags = DirtyFlags::PAINT.union(DirtyFlags::CHILD_NEEDS_LAYOUT);
    assert!(flags.contains(DirtyFlags::PAINT));
    assert!(!flags.contains(DirtyFlags::LAYOUT));

    // 2. 凹 L 形多边形耳切法三角化面积守恒 + 填充与描边精确命中。
    let l_shape = vec![
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 10.0],
        [10.0, 10.0],
        [10.0, 40.0],
        [0.0, 40.0],
    ];
    let path = PathPrim::new(l_shape, Color::rgb(40, 120, 220).into())
        .ok_or("valid path")?
        .with_stroke(PathStroke::new(Color::rgb(255, 255, 255).into(), 2.0))
        .with_scale(2.0);
    assert_eq!(path.scale(), 2.0);
    let tris = path.triangles();
    assert_eq!(tris.len(), 4);
    let total_area: f32 = tris
        .iter()
        .map(|[a, b, c]| {
            ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() * 0.5
        })
        .sum();
    // L 形真实面积 = 40*10 + 10*30 = 700.0
    assert!((total_area - 700.0).abs() < 0.01, "area={total_area}");
    assert!(path.contains(Point::new(5.0, 5.0)));
    assert!(path.contains(Point::new(5.0, 30.0)));
    assert!(!path.contains(Point::new(30.0, 30.0)));

    let mut scene = Scene::default();
    let id = scene.insert(None, Node::default().with_draw(Some(Primitive::Path(path))))?;
    assert_eq!(*scene.paint_items()[0].id(), id);
    Ok(())
}

#[test]
fn bounded_quad_batch_keeps_painter_order_inherited_clip_and_damage()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let rect = |x, y, w, h| Rect::from_xywh(x, y, w, h).ok_or("invalid test rect");
    let parent_clip = rect(0.0, 0.0, 20.0, 20.0)?;
    let batch_clip = rect(10.0, 0.0, 20.0, 20.0)?;
    let fill = Fill::Solid(apex_base::core::Color::rgb(127, 90, 32).into());
    let quad = |bounds| Quad::new(bounds, fill.clone());
    let parent = scene.insert(None, Node::default().with_clip(Some(parent_clip)))?;
    let id = scene.insert(
        Some(parent),
        Node::default().with_draw(Some(quad(parent_clip).into())),
    )?;
    let child = scene.insert(
        Some(id),
        Node::default().with_draw(Some(quad(parent_clip).into())),
    )?;
    let visible = quad(rect(11.0, 1.0, 4.0, 4.0)?);
    let offscreen = quad(rect(25.0, 1.0, 4.0, 4.0)?);
    scene.clear_damage();
    scene.take_changes();
    scene.set_quads(id, Some(batch_clip), [visible.clone(), offscreen])?;
    assert_eq!(scene.take_changes(), [SceneChange::Update(id)]);
    assert_eq!(scene.damage().rects().len(), 1);
    let items = scene.paint_items();
    assert_eq!(
        items.iter().map(|item| *item.id()).collect::<Vec<_>>(),
        [id, id, id, child]
    );
    assert_eq!(*items[1].clip(), rect(10.0, 0.0, 10.0, 20.0).ok());
    let mut culled = Vec::new();
    assert_eq!(
        scene.collect_paint_items_culled(parent_clip, &mut culled),
        1
    );
    assert_eq!(
        culled,
        [items[0].clone(), items[1].clone(), items[3].clone()]
    );
    scene.clear_damage();
    scene.remove(parent)?;
    assert!(scene.paint_items().is_empty());
    assert!(!scene.damage().rects().is_empty());
    assert!(scene.set_quads(id, Some(batch_clip), [visible]).is_err());
    Ok(())
}
