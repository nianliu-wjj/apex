//! Bounded collector rings and byte-budgeted snapshot exports.

mod common;

use apex::components::{Element, Role};
use apex::inspector::{CacheSummary, Inspector};

#[test]
fn collector_limits_and_budgeted_exports_are_exact() -> Result<(), Box<dyn std::error::Error>> {
    let mut inspector = Inspector::new();
    for invalid in [-1.0, f64::NAN, f64::INFINITY] {
        inspector.record_frame_ms(invalid);
    }
    for i in 0..520 {
        inspector.record_frame_ms(f64::from(i));
    }
    for i in 0..260 {
        inspector.record_event(format!("event-{i}"));
    }
    inspector.set_cache_summary(CacheSummary::new(3, 1, 1, 3, 1024));
    let snapshot = common::snapshot(&inspector, None)?;
    assert!(snapshot.nodes().is_empty());
    assert_eq!(snapshot.frame_durations_ms().len(), 512);
    assert_eq!(snapshot.frame_durations_ms()[0], 8.0);
    assert_eq!(snapshot.event_log().len(), 256);
    assert_eq!(snapshot.event_log()[0], "event-4");
    assert_eq!(snapshot.cache().shaping_hit_rate(), 0.75);
    assert_eq!(snapshot.cache().glyph_hit_rate(), 0.25);
    assert_eq!(snapshot.cache().gpu_texture_bytes(), 1024);
    assert_eq!(CacheSummary::default().shaping_hit_rate(), 1.0);
    assert_eq!(CacheSummary::default().glyph_hit_rate(), 1.0);
    let full = snapshot.to_json();
    for budget in 0..=full.len() + 1 {
        let limited = snapshot.to_json_budgeted(budget);
        assert!(limited.len() <= budget);
        if budget >= full.len() {
            assert_eq!(limited, full);
        }
    }
    Ok(())
}

#[test]
fn snapshot_tracks_preorder_roles_labels_and_paint_order() -> Result<(), Box<dyn std::error::Error>>
{
    let snapshot = common::snapshot(
        &Inspector::new(),
        Some(Element::column([Element::button("Click", || {})
            .width(20.0)
            .height(20.0)])),
    )?;
    assert_eq!(snapshot.nodes().len(), 2);
    assert_eq!(snapshot.nodes()[0].depth(), 0);
    assert_eq!(snapshot.nodes()[0].children_count(), 1);
    assert_eq!(snapshot.nodes()[1].depth(), 1);
    assert_eq!(snapshot.nodes()[1].children_count(), 0);
    assert_eq!(snapshot.nodes()[1].role(), Role::Button);
    assert_eq!(snapshot.nodes()[1].label(), Some("Click"));
    for (index, entry) in snapshot.paint_order().iter().enumerate() {
        assert_eq!(entry.order(), index);
        assert!(
            snapshot
                .nodes()
                .iter()
                .any(|node| node.id() == entry.node_id())
        );
        let _ = (entry.layer(), entry.is_clipped());
    }
    Ok(())
}
