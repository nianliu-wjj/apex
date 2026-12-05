use super::*;

#[test]
fn badge_truncation_counts_unicode_characters_and_preserves_short_values() {
    assert_eq!(truncate_badge("", 24), "");
    assert_eq!(truncate_badge("abc", 3), "abc");
    assert_eq!(truncate_badge("中文abc", 2), "中文…");
    assert_eq!(truncate_badge("a", 0), "…");
}

#[test]
fn feedback_announcements_and_settle_animation_handle_drop_cancel_and_reduced_motion()
-> Result<(), Box<dyn std::error::Error>> {
    let now = Instant::now();
    let rect = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("rect")?;
    let mut feedback = DragFeedback::default();
    assert_eq!(feedback.tick(now), Point::default());
    feedback.begin(1, rect, "card");
    assert_eq!(feedback.announcement(), "grabbed item 1");
    assert_eq!(feedback.overlay_badge(), Some("card"));
    feedback.update(Point::new(20.0, 40.0), Some(2));
    assert_eq!(feedback.announcement(), "over target 2");
    feedback.update(Point::new(20.0, 40.0), Some(2));
    feedback.finish_drop(2, now, false);
    assert!(feedback.is_settling());
    assert_eq!(feedback.announcement(), "dropped onto target 2");
    assert_eq!(feedback.overlay_badge(), None);
    assert_eq!(feedback.highlighted_target(), None);
    assert_eq!(
        feedback.tick(now + Duration::from_millis(100)),
        Point::new(10.0, 20.0)
    );
    assert_eq!(
        feedback.tick(now + Duration::from_millis(200)),
        Point::default()
    );
    assert!(!feedback.is_settling());
    feedback.begin(1, rect, "card");
    feedback.update(Point::new(20.0, 40.0), None);
    feedback.finish_cancel(now, false);
    assert_eq!(feedback.announcement(), "drag cancelled");
    assert_eq!(
        feedback.tick(now + Duration::from_millis(200)),
        Point::default()
    );
    for drop in [false, true] {
        feedback.begin(1, rect, "card");
        feedback.update(Point::new(20.0, 40.0), None);
        if drop {
            feedback.finish_drop(2, now, true);
        } else {
            feedback.finish_cancel(now, true);
        }
        assert!(!feedback.is_settling());
        assert_eq!(feedback.translate(), Point::default());
    }
    Ok(())
}
