//! V5 tests for `PaintCache` (`reuse_paint`), `MultiBufferDamage` (content hash + swapchain age),
//! `NamedHitTree`, and `RepaintFrame`.

extern crate apex as apex_base;
use apex_base::core::{Color, Point, Rect, Rgba};
use apex_base::scene::{
    DamageTracker, Fill, HitNode, MultiBufferDamage, Node, PaintCache, PaintItem, Primitive, Quad,
    RepaintFrame, Scene,
};

#[test]
fn paint_cache_reuses_unchanged_subtrees_with_zero_rebuilds_and_zero_buffer_reallocations()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let card_a = scene.insert(None, Node::default())?;
    let card_b = scene.insert(None, Node::default())?;

    let rect_a = Rect::from_xywh(0.0, 0.0, 100.0, 40.0).ok_or("rect_a")?;
    let rect_b = Rect::from_xywh(110.0, 0.0, 100.0, 40.0).ok_or("rect_b")?;
    let sample_quad = |r: Rect| {
        let mut s = Scene::default();
        let _ = s.insert(
            None,
            Node::default().with_draw(Some(Primitive::Quad(Quad::new(
                r,
                Fill::Solid(Rgba::from(Color::rgb(30, 60, 90))),
            )))),
        );
        s.paint_items()
    };
    let items_a = sample_quad(rect_a);
    let items_b = sample_quad(rect_b);

    let mut cache = PaintCache::new();
    let mut frame_buf: Vec<PaintItem> = Vec::with_capacity(16);

    // 第 1 帧冷启动：两个子树均 miss。
    assert!(!cache.reuse_paint(card_a, 1, 0, &mut frame_buf, |o| o.extend(items_a.clone())));
    assert!(!cache.reuse_paint(card_b, 1, 0, &mut frame_buf, |o| o.extend(items_b.clone())));
    assert_eq!(frame_buf.len(), 2);
    let steady_cap = frame_buf.capacity();

    // 稳态帧：revision 未变 -> 100% 命中 reuse_paint，且复用帧缓冲容量不发生重分配。
    for _ in 0..20 {
        frame_buf.clear();
        assert!(cache.reuse_paint(card_a, 1, 0, &mut frame_buf, |_| {}));
        assert!(cache.reuse_paint(card_b, 1, 0, &mut frame_buf, |_| {}));
        assert_eq!(frame_buf.len(), 2);
        assert_eq!(frame_buf.capacity(), steady_cap);
    }
    assert_eq!(cache.hits(), 40);
    assert_eq!(cache.misses(), 2);

    // 仅 card_a 改版 -> card_a 重建、card_b 继续复用。
    frame_buf.clear();
    assert!(!cache.reuse_paint(card_a, 2, 0, &mut frame_buf, |o| o.extend(items_a.clone())));
    assert!(cache.reuse_paint(card_b, 1, 0, &mut frame_buf, |_| {}));
    cache.compact();
    assert_eq!(cache.misses(), 3);
    Ok(())
}

#[test]
fn multi_buffer_damage_and_repaint_only_named_hit_tree_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut mb = MultiBufferDamage::new(3);
    let mut empty = DamageTracker::default();
    let r1 = Rect::from_xywh(10.0, 10.0, 20.0, 20.0).ok_or("r1")?;
    let r2 = Rect::from_xywh(200.0, 10.0, 20.0, 20.0).ok_or("r2")?;

    let mut d1 = DamageTracker::default();
    d1.record_change(Some(r1), None, 0.0);
    assert!(mb.commit_frame(&d1, 0x1111));
    // 同内容 hash 且无脏区 -> 跳过提交。
    assert!(!mb.commit_frame(&empty, 0x1111));

    let mut d2 = DamageTracker::default();
    d2.record_change(Some(r2), None, 0.0);
    assert!(mb.commit_frame(&d2, 0x2222));

    // 双缓冲 age=2 需覆盖过去 2 帧的脏区并集。
    let aged = mb.resolve_for_age(2);
    assert!(!aged.is_full_redraw());
    assert_eq!(aged.rects().len(), 2);
    // age=0（全新后台缓冲）必须退化为全帧重绘。
    assert!(mb.resolve_for_age(0).is_full_redraw());
    empty.clear();

    let mut scene = Scene::default();
    let n1 = scene.insert(None, Node::default())?;
    let n2 = scene.insert(None, Node::default())?;
    let mut frame = RepaintFrame::new();
    frame.mark_repaint(n1);
    assert!(frame.is_repaint_only());
    frame
        .hit_tree_mut()
        .upsert(HitNode::new(n1, "card.bg", r1, 1));
    frame
        .hit_tree_mut()
        .upsert(HitNode::new(n2, "card.badge", r1, 5));
    assert_eq!(
        frame
            .hit_tree()
            .hit_test(Point::new(15.0, 15.0))
            .map(HitNode::name),
        Some("card.badge")
    );
    assert!(frame.hit_tree().by_name("card.bg").is_some());
    frame.finish_frame();
    assert!(!frame.is_repaint_only());
    Ok(())
}
