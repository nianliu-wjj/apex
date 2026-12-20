use apex::runtime::Point;
use apex::runtime::dnd::{Activation, ActivationDecision};
use std::time::{Duration, Instant};

#[test]
fn every_activation_policy_checks_threshold_boundaries() {
    let now = Instant::now();
    let origin = Point::default();
    let point = Point::new(3.0, 4.0);
    assert_eq!(Activation::default(), Activation::Distance(4.0));
    assert_eq!(
        Activation::Immediate.evaluate(origin, now, origin, now),
        ActivationDecision::Activate
    );
    assert_eq!(
        Activation::Distance(5.0).evaluate(origin, now, point, now),
        ActivationDecision::Activate
    );
    assert_eq!(
        Activation::Distance(6.0).evaluate(origin, now, point, now),
        ActivationDecision::Wait
    );
    assert_eq!(
        Activation::Distance(-1.0).evaluate(origin, now, origin, now),
        ActivationDecision::Activate
    );
    let delay = Activation::Delay {
        millis: 100,
        tolerance: 5.0,
    };
    assert_eq!(
        delay.evaluate(origin, now, point, now),
        ActivationDecision::Wait
    );
    assert_eq!(
        delay.evaluate(origin, now, point, now + Duration::from_millis(100)),
        ActivationDecision::Activate
    );
    assert_eq!(
        delay.evaluate(
            origin,
            now,
            Point::new(6.0, 0.0),
            now + Duration::from_secs(1)
        ),
        ActivationDecision::Cancel
    );
    let either = Activation::DelayOrDistance {
        millis: 100,
        tolerance: 2.0,
        distance: 5.0,
    };
    assert_eq!(
        either.evaluate(origin, now, origin, now),
        ActivationDecision::Wait
    );
    assert_eq!(
        either.evaluate(origin, now, origin, now + Duration::from_millis(100)),
        ActivationDecision::Activate
    );
    assert_eq!(
        either.evaluate(origin, now, point, now),
        ActivationDecision::Activate
    );
    assert_eq!(
        either.evaluate(
            origin,
            now,
            Point::new(3.0, 0.0),
            now + Duration::from_secs(1)
        ),
        ActivationDecision::Wait
    );
    assert_eq!(
        delay.evaluate(origin, now + Duration::from_secs(1), origin, now),
        ActivationDecision::Wait
    );
}
