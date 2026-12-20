//! Click interval, distance, reset and saturation boundaries.

use apex::components::ClickTracker;
use apex::core::Point;
use std::time::{Duration, Instant};

#[test]
fn click_tracker_uses_inclusive_time_and_distance_boundaries() {
    let now = Instant::now();
    let mut tracker = ClickTracker::new(Duration::from_millis(100), 5.0);
    assert_eq!(tracker.register_down(Point::new(0.0, 0.0), now), 1);
    assert_eq!(
        tracker.register_down(Point::new(3.0, 4.0), now + Duration::from_millis(100)),
        2
    );
    assert_eq!(
        tracker.register_down(Point::new(3.0, 4.0), now + Duration::from_millis(201)),
        1
    );
    assert_eq!(
        tracker.register_down(Point::new(9.0, 4.0), now + Duration::from_millis(202)),
        1
    );
    tracker.reset();
    assert_eq!(
        tracker.register_down(Point::new(9.0, 4.0), now + Duration::from_millis(203)),
        1
    );
    for _ in 0..300 {
        tracker.register_down(Point::new(9.0, 4.0), now + Duration::from_millis(203));
    }
    assert_eq!(
        tracker.register_down(Point::new(9.0, 4.0), now + Duration::from_millis(203)),
        u8::MAX
    );
    let mut defaults = ClickTracker::default();
    assert_eq!(defaults.register_down(Point::new(0.0, 0.0), now), 1);
}
