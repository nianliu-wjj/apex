//! P1 tests for `ShadowQuad` per-corner & inset modes, `Node`/`PaintItem` `LayerSpec`
//! inheritance, zero-reallocation `PaintScratch` traversal, and `BoundsTree` spatial occlusion.

extern crate apex as apex_base;
use apex_base::core::{Color, Point, Rect, Rgba};
use apex_base::scene::{
    BlendMode, BoundsTree, Fill, LayerSpec, Node, PaintScratch, Primitive, Quad, Scene, ShadowQuad,
};

#[test]
fn shadow_quad_supports_per_corner_radii_and_inset_mode() -> Result<(), Box<dyn std::error::Error>>
{
    let rect = Rect::from_xywh(10.0, 10.0, 100.0, 40.0).ok_or("rect")?;
    let outer = ShadowQuad::new(rect, Rgba::new(Color::rgb(0, 0, 0), 80))
        .with_corners([4.0, 8.0, 12.0, 16.0])
        .with_spread(2.0)
        .with_blur(10.0);
    assert!(!outer.is_inset());
    assert_eq!(outer.effective_corners(), [6.0, 10.0, 14.0, 18.0]);

    let inset = ShadowQuad::new(rect, Rgba::new(Color::rgb(0, 0, 0), 100))
        .with_corners([4.0, 8.0, 12.0, 16.0])
        .with_inset(true)
        .with_blur(8.0);
    assert!(inset.is_inset());
    assert_eq!(inset.effective_corners(), [4.0, 8.0, 12.0, 16.0]);
    Ok(())
}

#[test]
fn scene_inherits_layer_spec_reuses_paint_scratch_and_bounds_tree_assigns_order()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let r1 = Rect::from_xywh(0.0, 0.0, 80.0, 40.0).ok_or("r1")?;
    let r2 = Rect::from_xywh(100.0, 0.0, 80.0, 40.0).ok_or("r2")?;
    let r_overlap = Rect::from_xywh(20.0, 10.0, 80.0, 40.0).ok_or("r_overlap")?;

    let parent = scene.insert(
        None,
        Node::default().with_layer_spec(Some(
            LayerSpec::new()
                .with_opacity(0.5)
                .with_blend(BlendMode::Multiply)
                .with_backdrop_blur(8.0),
        )),
    )?;
    let child = scene.insert(
        Some(parent),
        Node::default()
            .with_draw(Some(Primitive::Quad(Quad::new(
                r1,
                Fill::Solid(Rgba::from(Color::rgb(255, 0, 0))),
            ))))
            .with_layer_spec(Some(LayerSpec::new().with_opacity(0.5))),
    )?;

    let mut items = Vec::with_capacity(16);
    let mut scratch = PaintScratch::with_capacity(16);
    let cap_items = items.capacity();
    let cap_scratch = scratch.capacity();

    for _ in 0..10 {
        scene.collect_paint_items_with_scratch(&mut items, &mut scratch);
        assert_eq!(items.len(), 1);
        assert_eq!(items.capacity(), cap_items);
        assert_eq!(scratch.capacity(), cap_scratch);
    }

    // 验证组透明度叠加 (0.5 * 0.5 = 0.25) 与混合/背景模糊继承。
    let inherited = items[0].layer_spec().ok_or("missing layer spec")?;
    assert!((inherited.opacity() - 0.25).abs() < 1e-4);
    assert_eq!(inherited.blend(), BlendMode::Multiply);
    assert_eq!(inherited.backdrop_blur(), 8.0);

    // BoundsTree：非重叠项共享 order 0，重叠项自动抬升至 order 1。
    let mut tree = BoundsTree::new();
    let n2 = scene.insert(None, Node::default())?;
    let n3 = scene.insert(None, Node::default())?;
    assert_eq!(tree.insert(child, r1), 0);
    assert_eq!(tree.insert(n2, r2), 0);
    assert_eq!(tree.insert(n3, r_overlap), 1);
    assert_eq!(tree.len(), 3);
    assert_eq!(
        tree.hit_test(Point::new(30.0, 20.0)).map(|e| e.id()),
        Some(n3)
    );
    assert_eq!(
        tree.hit_test(Point::new(150.0, 20.0)).map(|e| e.id()),
        Some(n2)
    );
    Ok(())
}
