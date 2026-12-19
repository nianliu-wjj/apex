//! V5 tests for per-frame 1000Hz pointer and scroll coalescing (`PointerCoalescer`).

use apex::core::Point;
use apex::runtime::{PointerCoalescer, ScrollDelta};

#[test]
fn pointer_coalescer_collapses_1000hz_burst_into_one_latest_coordinate_per_frame() {
    let mut coalescer = PointerCoalescer::new();
    for i in 1..=1000 {
        coalescer.push_move(Point::new(f64::from(i), f64::from(i) * 0.5));
    }
    assert!(coalescer.has_pending());
    assert_eq!(coalescer.received_moves(), 1000);
    assert_eq!(coalescer.coalesced_drops(), 999);

    let flushed = coalescer.take_move();
    assert_eq!(flushed, Some(Point::new(1000.0, 500.0)));
    assert_eq!(coalescer.flushed_moves(), 1);
    assert!(!coalescer.has_pending());
    assert_eq!(coalescer.take_move(), None);
}

#[test]
fn pointer_coalescer_accumulates_scroll_deltas_per_unit_in_single_frame() {
    let mut coalescer = PointerCoalescer::new();
    coalescer.push_scroll(ScrollDelta::Lines(Point::new(0.0, 1.0)));
    coalescer.push_scroll(ScrollDelta::Lines(Point::new(0.5, 2.0)));
    coalescer.push_scroll(ScrollDelta::Pixels(Point::new(4.0, -10.0)));
    coalescer.push_scroll(ScrollDelta::Pixels(Point::new(6.0, -20.0)));

    let scrolls = coalescer.take_scrolls();
    assert_eq!(scrolls.len(), 2);
    assert_eq!(scrolls[0], ScrollDelta::Lines(Point::new(0.5, 3.0)));
    assert_eq!(scrolls[1], ScrollDelta::Pixels(Point::new(10.0, -30.0)));
    assert!(!coalescer.has_pending());
}
