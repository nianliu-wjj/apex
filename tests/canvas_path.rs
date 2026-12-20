//! Bezier endpoints, winding and triangulation against polygon area.

extern crate apex as apex_base;
use apex_base::canvas::{FillRule, Path, PathPoint, contains_point, flatten_path, tessellate_fill};

#[test]
fn flattening_handles_empty_closed_and_degenerate_curves() {
    assert_eq!(Path::new().bounds(), None);
    assert!(flatten_path(&[], 0.5).is_empty());
    let mut path = Path::new();
    path.move_to(0.0, 0.0)
        .quad_to(10.0, 20.0, 20.0, 0.0)
        .cubic_to(30.0, 0.0, 30.0, 0.0, 20.0, 0.0)
        .close()
        .close();
    let points = flatten_path(path.verbs(), 0.05);
    assert_eq!(points.first(), Some(&PathPoint::new(0.0, 0.0)));
    assert_eq!(points.last(), points.first());
    assert!(points.len() > 8);
    let mut straight = Path::new();
    straight
        .move_to(0.0, 0.0)
        .quad_to(1.0, 1.0, 2.0, 2.0)
        .cubic_to(3.0, 3.0, 4.0, 4.0, 5.0, 5.0);
    assert_eq!(flatten_path(straight.verbs(), 8.0).len(), 3);
    assert_eq!(straight.bounds(), Some((0.0, 0.0, 5.0, 5.0)));
}

#[test]
fn tessellation_preserves_concave_area_in_both_orientations() {
    let polygon = [
        PathPoint::new(0.0, 0.0),
        PathPoint::new(4.0, 0.0),
        PathPoint::new(4.0, 1.0),
        PathPoint::new(1.0, 1.0),
        PathPoint::new(1.0, 4.0),
        PathPoint::new(0.0, 4.0),
    ];
    for vertices in [polygon.to_vec(), polygon.into_iter().rev().collect()] {
        let triangles = tessellate_fill(&vertices);
        assert_eq!(triangles.len(), 4);
        let area: f32 = triangles
            .iter()
            .map(|t| {
                let [a, b, c] = *t.indices();
                let [a, b, c] = [vertices[a], vertices[b], vertices[c]];
                ((*b.x() - *a.x()) * (*c.y() - *a.y()) - (*b.y() - *a.y()) * (*c.x() - *a.x()))
                    .abs()
                    / 2.0
            })
            .sum();
        assert!((area - 7.0).abs() < 1e-6);
        for rule in [FillRule::NonZero, FillRule::EvenOdd] {
            assert!(contains_point(&vertices, PathPoint::new(0.5, 3.0), rule));
            assert!(!contains_point(&vertices, PathPoint::new(2.0, 2.0), rule));
            assert!(!contains_point(
                &vertices[..2],
                PathPoint::new(0.5, 0.5),
                rule
            ));
        }
    }
    for vertices in [
        vec![],
        vec![PathPoint::new(0.0, 0.0)],
        vec![PathPoint::new(0.0, 0.0); 5],
    ] {
        assert!(tessellate_fill(&vertices).is_empty());
    }
}
