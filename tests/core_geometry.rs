//! Logical geometry and physical drawable bounds.

extern crate apex as apex_base;
use apex_base::core::{PhysicalSize, Point, Rect, RoundedRectHit};

#[test]
fn invalid_rectangles_and_nondrawable_extents_are_rejected() {
    for [x, y, w, h] in [
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, -1.0],
        [0.0, f32::NAN, 1.0, 1.0],
        [f32::MAX, 0.0, f32::MAX, 1.0],
        [0.0, 0.0, 1.0, f32::INFINITY],
    ] {
        assert_eq!(Rect::from_xywh(x, y, w, h), None);
    }
    assert_eq!(Rect::from_edges(-f32::MAX, 0.0, f32::MAX, 1.0), None);
    for (w, h, drawable) in [
        (0, 0, false),
        (1, 0, false),
        (0, 1, false),
        (u32::MAX, 1, true),
    ] {
        assert_eq!(PhysicalSize::new(w, h).is_drawable(), drawable);
    }
}

#[test]
fn intersection_and_containment_agree_on_half_open_edges() -> Result<(), &'static str> {
    let rect = Rect::from_xywh(-2.0, -3.0, 5.0, 7.0).ok_or("rectangle")?;
    let overlap = Rect::from_xywh(1.0, 2.0, 6.0, 7.0).ok_or("overlap")?;
    let adjacent = Rect::from_xywh(3.0, -3.0, 5.0, 7.0).ok_or("neighbor")?;
    assert_eq!(rect.size(), [5.0, 7.0]);
    assert_eq!(
        rect.intersect(overlap).map(Rect::edges),
        Some([1.0, 2.0, 3.0, 4.0])
    );
    assert_eq!(rect.intersect(overlap), overlap.intersect(rect));
    assert_eq!(rect.intersect(adjacent), None);
    for (point, inside) in [
        (Point::ZERO, true),
        (Point::new(-2.0, -3.0), true),
        (Point::new(-2.1, 0.0), false),
        (Point::new(3.0, 0.0), false),
        (Point::new(0.0, -3.1), false),
        (Point::new(0.0, 4.0), false),
        (Point::new(f64::NAN, 0.0), false),
    ] {
        assert_eq!(rect.contains(point), inside);
    }
    Ok(())
}

#[test]
fn rounded_and_rotated_shape_hit_rejects_cutout_corners() -> Result<(), &'static str> {
    let bounds = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("bounds")?;
    let rounded = RoundedRectHit::new(bounds, 24.0);
    assert!(rounded.contains(Point::new(50.0, 50.0)));
    assert!(rounded.contains(Point::new(15.0, 15.0)));
    // (1, 1) 落在半径 24 的圆角裁剪外，应命中穿透（false）。
    assert!(!rounded.contains(Point::new(1.0, 1.0)));

    let rotated =
        RoundedRectHit::new(bounds, 0.0).with_rotation_radians(std::f32::consts::FRAC_PI_4);
    assert!(rotated.contains(Point::new(50.0, 50.0)));
    // 旋转 45 度后原角点 (98, 98) 已被转离内部区域。
    assert!(!rotated.contains(Point::new(98.0, 98.0)));
    Ok(())
}
