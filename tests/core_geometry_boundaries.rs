//! Finite rectangles and half-open hit testing.

extern crate apex as apex_base;
use apex_base::core::{PhysicalSize, Point, Rect};

#[test]
fn rectangle_validation_rejects_every_invalid_axis() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for edges in [
            [bad, 0.0, 2.0, 2.0],
            [0.0, bad, 2.0, 2.0],
            [0.0, 0.0, bad, 2.0],
            [0.0, 0.0, 2.0, bad],
        ] {
            assert!(Rect::from_edges(edges[0], edges[1], edges[2], edges[3]).is_none());
        }
    }
    for (width, height) in [(0.0, 1.0), (1.0, 0.0), (-1.0, 1.0), (1.0, -1.0)] {
        assert!(Rect::from_xywh(0.0, 0.0, width, height).is_none());
    }
    assert!(Rect::from_edges(-f32::MAX, 0.0, f32::MAX, 1.0).is_none());
}

#[test]
fn hit_testing_and_intersections_use_half_open_edges() -> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(-2.0, -3.0, 4.0, 6.0).ok_or("rectangle")?;
    assert_eq!(rect.edges(), [-2.0, -3.0, 2.0, 3.0]);
    assert_eq!(rect.size(), [4.0, 6.0]);
    for (point, expected) in [
        (Point::new(-2.0, -3.0), true),
        (Point::ZERO, true),
        (Point::new(2.0, 0.0), false),
        (Point::new(0.0, 3.0), false),
        (Point::new(-3.0, 0.0), false),
        (Point::new(0.0, -4.0), false),
        (Point::new(f64::NAN, 0.0), false),
    ] {
        assert_eq!(rect.contains(point), expected, "{point:?}");
    }
    assert_eq!(rect.intersect(rect), Some(rect));
    let other = Rect::from_xywh(1.0, 2.0, 4.0, 4.0).ok_or("other")?;
    assert_eq!(
        rect.intersect(other).map(Rect::edges),
        Some([1.0, 2.0, 2.0, 3.0])
    );
    assert_eq!(rect.intersect(other), other.intersect(rect));
    assert_eq!(
        rect.intersect(Rect::from_xywh(2.0, 0.0, 1.0, 1.0).ok_or("touching")?),
        None
    );
    for (width, height) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert_eq!(
            PhysicalSize::new(width, height).is_drawable(),
            width > 0 && height > 0
        );
    }
    Ok(())
}
