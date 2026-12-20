//! Path input validation and stroke normalization.

extern crate apex as apex_base;
use apex_base::core::{Color, Point, Rgba};
use apex_base::scene::{LineCap, LineJoin, PathPrim, PathStroke};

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

#[test]
fn path_scale_and_aa_fallbacks_preserve_finite_meshes_for_repeated_vertices()
-> Result<(), Box<dyn std::error::Error>> {
    let color = Color::rgb(1, 2, 3).into();
    let points = vec![
        [0.0, 0.0],
        [0.0, 10.0],
        [10.0, 10.0],
        [10.0, 0.0],
        [10.0, 0.0],
    ];
    let path = PathPrim::new(points.clone(), color).ok_or("path")?;
    assert_eq!(path.points(), points);
    assert_eq!(path.fill(), color);
    assert!(path.stroke().is_none());
    assert!(path.stroke_aa_triangles(1.0).is_empty());
    for (scale, expected) in [
        (0.0, 0.5),
        (10.0, 4.0),
        (f32::NAN, 1.0),
        (f32::INFINITY, 1.0),
    ] {
        assert_eq!(path.clone().with_scale(scale).scale(), expected);
    }
    let stroke = path.clone().with_stroke(
        PathStroke::new(color, 2.0)
            .with_join(LineJoin::Miter)
            .with_miter_limit(1.0),
    );
    for aa in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(path.fill_aa_triangles(aa), path.fill_aa_triangles(1.0));
        assert_eq!(
            stroke.stroke_aa_triangles(aa),
            stroke.stroke_aa_triangles(1.0)
        );
    }
    let mesh = stroke.stroke_aa_triangles(1.0);
    assert!(!mesh.is_empty());
    assert!(
        mesh.iter()
            .flatten()
            .all(|vertex| vertex.pos().iter().all(|value| value.is_finite()))
    );
    Ok(())
}

#[test]
fn degenerate_polygon_fan_and_duplicate_segment_hits_are_defined()
-> Result<(), Box<dyn std::error::Error>> {
    let color = Color::rgb(1, 2, 3).into();
    let line = PathPrim::new(vec![[0.0, 0.0], [1.0, 1.0], [2.0, 2.0], [3.0, 3.0]], color)
        .ok_or("line bounds")?;
    assert_eq!(
        line.triangles(),
        vec![
            [[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]],
            [[0.0, 0.0], [2.0, 2.0], [3.0, 3.0]]
        ]
    );
    let outline = PathPrim::new(
        vec![
            [0.0, 0.0],
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ],
        Rgba::new(Color::default(), 0),
    )
    .ok_or("outline")?
    .with_stroke(PathStroke::new(color, 2.0));
    assert!(outline.contains(Point::new(-0.5, 0.0)));
    assert!(outline.contains(Point::new(10.5, 5.0)));
    assert!(!outline.contains(Point::new(5.0, 5.0)));
    assert!(!outline.contains(Point::new(12.0, 5.0)));
    Ok(())
}
