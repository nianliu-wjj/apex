use apex::runtime::dnd::{CollisionKind, DropTarget, detect_collision, resolve_best_collision};
use apex::runtime::{Point, Rect};

#[test]
fn collision_metrics_and_ranking_cover_kind_priority_distance_and_empty_input()
-> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(0.0, 0.0, 10.0, 10.0).ok_or("rect")?;
    let center = Point::new(5.0, 5.0);
    let pointer = DropTarget::new(1, rect);
    let intersection = DropTarget::new(2, rect).with_collision(CollisionKind::RectIntersection);
    let closest = DropTarget::new(3, rect).with_collision(CollisionKind::ClosestCenter);
    let a = detect_collision(rect, center, &pointer).ok_or("pointer")?;
    let b = detect_collision(rect, center, &intersection).ok_or("overlap")?;
    let c = detect_collision(rect, center, &closest).ok_or("closest")?;
    assert_eq!(
        (
            a.target_id(),
            a.priority(),
            a.metric(),
            b.metric(),
            c.metric()
        ),
        (1, 0, 1.0, 1.0, 1.0)
    );
    assert_eq!(
        resolve_best_collision([c, b, a]).map(|c| c.target_id()),
        Some(1)
    );
    let priority = detect_collision(rect, center, &closest.with_priority(5)).ok_or("priority")?;
    assert_eq!(
        resolve_best_collision([a, priority]).map(|c| c.target_id()),
        Some(3)
    );
    let far = detect_collision(rect, Point::new(0.0, 0.0), &pointer).ok_or("edge")?;
    assert_eq!(
        resolve_best_collision([far, a]).map(|c| c.metric()),
        Some(1.0)
    );
    assert!(detect_collision(rect, Point::new(11.0, 5.0), &pointer).is_none());
    let outside = Rect::from_xywh(20.0, 20.0, 5.0, 5.0).ok_or("outside")?;
    assert!(detect_collision(outside, center, &intersection).is_none());
    assert!(resolve_best_collision([]).is_none());
    Ok(())
}
