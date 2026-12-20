//! V5 tests for `(NodeId, content_rev, known, available)` `MeasurementCache` and
//! `SegmentedDocumentShaper` long-document viewport-only shaping.

use apex::scene::{Node, Scene};
use apex::text::{
    AvailableExtentKey, CachedMeasurement, MeasureCacheKey, MeasurementCache,
    SegmentedDocumentShaper, TextStyle, TextSystem,
};

#[test]
fn measurement_cache_achieves_over_95_percent_hit_rate_and_invalidates_per_node()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let n1 = scene.insert(None, Node::default())?;
    let n2 = scene.insert(Some(n1), Node::default())?;

    let mut cache = MeasurementCache::with_capacity(256);
    let k1 = MeasureCacheKey::new(
        n1,
        1,
        None,
        None,
        AvailableExtentKey::definite(320.0),
        AvailableExtentKey::MaxContent,
    );
    let k2 = MeasureCacheKey::new(
        n2,
        1,
        None,
        None,
        AvailableExtentKey::definite(320.0),
        AvailableExtentKey::MaxContent,
    );

    assert!(cache.get(&k1).is_none());
    cache.insert(k1, CachedMeasurement::new(120.0, 20.0, Some(15.0)));
    assert!(cache.get(&k2).is_none());
    cache.insert(k2, CachedMeasurement::new(80.0, 20.0, Some(15.0)));

    for _ in 0..100 {
        assert_eq!(cache.get(&k1).map(CachedMeasurement::width), Some(120.0));
        assert_eq!(cache.get(&k2).map(CachedMeasurement::width), Some(80.0));
    }
    assert!(cache.hit_rate() > 0.98);

    // 节点内容版本递增或显式失效只驱逐目标节点，不影响兄弟节点缓存。
    cache.invalidate_node(n1);
    assert!(cache.get(&k1).is_none());
    assert_eq!(cache.get(&k2).map(CachedMeasurement::width), Some(80.0));
    Ok(())
}

#[test]
fn segmented_document_shaper_shapes_only_viewport_segments_and_caches_re_reads()
-> Result<(), Box<dyn std::error::Error>> {
    let mut doc = String::new();
    for i in 0..400 {
        doc.push_str(&format!(
            "Paragraph #{i}: Apex segmented shaping benchmark line.\n"
        ));
    }
    let mut shaper = SegmentedDocumentShaper::new(doc, 22.0, Some(480.0));
    assert!(shaper.segment_count() >= 400);

    let mut text = TextSystem::new();
    let visible = shaper.shape_visible(&mut text, TextStyle::default(), 0.0, 220.0, 2)?;
    assert!(visible.start == 0 && visible.end < 30);
    // 视口外段落完全不被 shape，避免长文本 128 LRU 悬崖。
    assert!(shaper.shaped_segment_count() < 30);
    assert!(shaper.segment(350).is_some_and(|s| !s.is_shaped()));

    // 重复查询同一视口应 100% 命中已整形缓存（总命中率 > 95%）。
    for _ in 0..30 {
        let _ = shaper.shape_visible(&mut text, TextStyle::default(), 0.0, 220.0, 2)?;
    }
    assert!(shaper.hit_rate() > 0.95);
    Ok(())
}
