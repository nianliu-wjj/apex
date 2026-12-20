//! Tests for offscreen layer scheduling, retained subtree layer caching, background tiling,
//! callback primitives, coverage strip IR, viewport culling, and interleaved draw batching.

extern crate apex as apex_base;
use apex_base::core::{Color, PhysicalSize, Rect, Rgba};
use apex_base::scene::{
    BackgroundImageSpec, BackgroundRepeat, BackgroundScope, BackgroundSize, BlendMode,
    CallbackPrimitive, Fill, IntermediateTextureError, LayerEffect, LayerSchedule, Node, PathPrim,
    Quad, RetainedLayerCache, Scene, StripEncoder,
};

#[test]
fn layer_schedule_enforces_intermediate_texture_budget() -> Result<(), Box<dyn std::error::Error>> {
    let mut schedule = LayerSchedule::new(2);
    let root_layer = LayerEffect::default().with_opacity(0.85);
    let nested = LayerEffect::default().with_blend_mode(BlendMode::Multiply);
    let deepest = LayerEffect::default().with_backdrop_blur(12.0);

    let t0 = schedule.push(root_layer)?;
    let t1 = schedule.push(nested)?;
    assert_eq!(schedule.active_count(), 2);
    assert_eq!(schedule.peak_count(), 2);
    assert_eq!(
        schedule.push(deepest),
        Err(IntermediateTextureError::LimitReached {
            requested: 3,
            limit: 2,
        })
    );
    schedule.pop(t1);
    assert_eq!(schedule.active_count(), 1);
    let t2 = schedule.push(deepest)?;
    assert_eq!(schedule.peak_count(), 2);
    schedule.pop(t2);
    schedule.pop(t0);
    assert_eq!(schedule.active_count(), 0);
    assert_eq!(BlendMode::ALL.len(), 16);
    Ok(())
}

#[test]
fn retained_layer_cache_reuses_static_subtrees_and_defers_during_resize()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let bounds = Rect::from_xywh(0.0, 0.0, 320.0, 240.0).ok_or("bounds")?;
    let mut cache = RetainedLayerCache::new();

    // 首次评估复杂子树未命中，建立缓存。
    let first = cache.evaluate_subtree(root, bounds, 12, 0x1111_2222);
    assert!(!first);
    assert_eq!(*cache.stats().misses(), 1);
    assert_eq!(*cache.stats().rebuilds(), 1);

    // 签名不变时命中缓存，不重建。
    let second = cache.evaluate_subtree(root, bounds, 12, 0x1111_2222);
    assert!(second);
    assert_eq!(*cache.stats().hits(), 1);
    assert_eq!(*cache.stats().rebuilds(), 1);

    // resize 后进入 16 帧稳定窗口，窗口内跳过缓存重建。
    cache.on_resize();
    for _ in 0..16 {
        let hit = cache.evaluate_subtree(root, bounds, 12, 0x3333_4444);
        assert!(!hit);
    }
    assert_eq!(*cache.stats().skipped_for_resize(), 16);
    assert_eq!(*cache.stats().rebuilds(), 1);

    // 第 17 帧窗口稳定，重新建立新签名的子树缓存。
    assert!(!cache.evaluate_subtree(root, bounds, 12, 0x3333_4444));
    assert_eq!(*cache.stats().rebuilds(), 2);
    assert!(cache.evaluate_subtree(root, bounds, 12, 0x3333_4444));
    assert_eq!(*cache.stats().hits(), 2);
    Ok(())
}

#[test]
fn background_image_spec_covers_repeats_and_caps_tiles_at_400()
-> Result<(), Box<dyn std::error::Error>> {
    let container = Rect::from_xywh(0.0, 0.0, 200.0, 100.0).ok_or("container")?;
    let image_size = PhysicalSize::new(50, 50);

    let cover = BackgroundImageSpec::new()
        .with_size(BackgroundSize::Cover)
        .with_scope(BackgroundScope::Window);
    let cover_tiles = cover.compute_tiles(container, image_size);
    assert_eq!(cover_tiles.len(), 1);
    let [cw, ch] = cover_tiles[0].size();
    assert!((cw - 200.0).abs() < 0.01);
    assert!((ch - 200.0).abs() < 0.01);

    // 超细瓦片平铺不得超过 400 瓦片硬上限，防止恶意/极端尺寸拖垮帧预算。
    let repeat_spec = BackgroundImageSpec::new()
        .with_size(BackgroundSize::Exact {
            width: 5.0,
            height: 5.0,
        })
        .with_repeat(BackgroundRepeat::Repeat)
        .with_scope(BackgroundScope::Terminal);
    let tiles = repeat_spec.compute_tiles(container, image_size);
    assert_eq!(tiles.len(), 400);
    Ok(())
}

#[test]
fn coverage_strip_encoder_produces_sparse_alpha_for_path() -> Result<(), Box<dyn std::error::Error>>
{
    let triangle = PathPrim::new(
        vec![[4.0, 4.0], [20.0, 4.0], [12.0, 20.0]],
        Rgba::from(Color::rgb(220, 40, 40)),
    )
    .ok_or("triangle")?;
    let hash_a = triangle.geometry_hash();
    let hash_b = triangle.clone().geometry_hash();
    assert_eq!(hash_a, hash_b);

    let encoded = StripEncoder::encode_path(&triangle, 1.0);
    assert!(!encoded.strips().is_empty());
    assert!(encoded.alphas().iter().any(|&a| a > 0));
    Ok(())
}

#[test]
fn viewport_culling_and_interleaved_batching_preserve_draw_order()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let visible_rect = Rect::from_xywh(10.0, 10.0, 40.0, 40.0).ok_or("visible")?;
    let offscreen_rect = Rect::from_xywh(500.0, 500.0, 40.0, 40.0).ok_or("offscreen")?;
    let viewport = Rect::from_xywh(0.0, 0.0, 200.0, 200.0).ok_or("viewport")?;

    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(visible_rect, Fill::Solid(Color::rgb(10, 20, 30).into())).into(),
        )),
    )?;
    let path = PathPrim::new(
        vec![[15.0, 15.0], [45.0, 15.0], [30.0, 45.0]],
        Color::rgb(200, 100, 50).into(),
    )
    .ok_or("path")?;
    scene.insert(None, Node::default().with_draw(Some(path.into())))?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            CallbackPrimitive::new(7, visible_rect)
                .with_user_tag(99)
                .into(),
        )),
    )?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(visible_rect, Fill::Solid(Color::rgb(40, 50, 60).into())).into(),
        )),
    )?;
    // 屏外节点必须被视口裁剪掉。
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(offscreen_rect, Fill::Solid(Color::rgb(90, 90, 90).into())).into(),
        )),
    )?;

    let mut culled_items = Vec::new();
    let culled = scene.collect_paint_items_culled(viewport, &mut culled_items);
    assert_eq!(culled, 1);
    assert_eq!(culled_items.len(), 4);

    // 交错顺序 Quad -> Path -> Callback -> Quad 必须拆成 4 个有序批次，保持精确遮挡关系。
    let batches = Scene::plan_batches(&culled_items);
    assert_eq!(batches.len(), 4);
    assert_eq!(batches[0].range(), 0..1);
    assert_eq!(batches[1].range(), 1..2);
    assert_eq!(batches[2].range(), 2..3);
    assert_eq!(batches[3].range(), 3..4);

    // 损伤区统计须报告瓦片数量与像素面积。
    assert!(scene.damage().tile_count() > 0 || scene.damage().is_full_redraw());
    Ok(())
}
