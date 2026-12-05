//! Path input validation and stroke normalization.

use apex_core::{Color, Point};
use apex_scene::{LineCap, LineJoin, PathPrim, PathStroke};

#[test]
fn invalid_paths_and_stroke_parameters_are_normalized() -> Result<(), Box<dyn std::error::Error>> {
    let color = Color::rgb(1, 2, 3).into();
    for points in [
        vec![],
        vec![[0.0, 0.0]; 2],
        vec![[0.0, 0.0]; 3],
        vec![[0.0, 0.0], [f32::NAN, 1.0], [2.0, 3.0]],
        vec![[0.0, 0.0], [1.0, f32::INFINITY], [2.0, 3.0]],
    ] {
        assert!(PathPrim::new(points, color).is_none());
    }
    let path = PathPrim::new(vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]], color).ok_or("path")?;
    assert!(path.contains(Point::new(1.0, 1.0)));
    assert!(!path.contains(Point::new(9.0, 9.0)));
    assert!(!path.contains(Point::new(f64::NAN, 1.0)));
    for (width, expected) in [
        (-1.0, 0.5),
        (0.0, 0.5),
        (2.0, 2.0),
        (f32::NAN, 1.0),
        (f32::INFINITY, 1.0),
    ] {
        assert_eq!(PathStroke::new(color, width).width(), expected);
    }
    for (limit, expected) in [
        (-1.0, 1.0),
        (0.0, 1.0),
        (2.0, 2.0),
        (f32::NAN, 4.0),
        (f32::INFINITY, 4.0),
    ] {
        let stroke = PathStroke::new(color, 1.0)
            .with_miter_limit(limit)
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Bevel);
        assert_eq!(stroke.miter_limit(), expected);
        assert_eq!(stroke.cap(), LineCap::Round);
        assert_eq!(stroke.join(), LineJoin::Bevel);
        assert_eq!(stroke.color(), color);
    }
    Ok(())
}
