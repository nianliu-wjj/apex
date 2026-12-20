//! Integration tests for GPU-ready vector stroke tessellation (Miter/Bevel/Round joins & caps)
//! and analytic antialiasing fringe meshes (`apex_base::scene::PathPrim`).

extern crate apex as apex_base;
use apex_base::core::{Color, Rgba};
use apex_base::scene::{LineCap, LineJoin, PathPrim, PathStroke};

#[test]
fn fill_aa_mesh_emits_interior_core_and_perimeter_aa_fringe()
-> Result<(), Box<dyn std::error::Error>> {
    let square = vec![[10.0, 10.0], [50.0, 10.0], [50.0, 50.0], [10.0, 50.0]];
    let path = PathPrim::new(square, Color::rgb(40, 160, 240).into()).ok_or("square")?;
    let aa_tris = path.fill_aa_triangles(1.0);
    // 2 core triangles + 4 edges * 2 AA fringe triangles = 10 triangles.
    assert_eq!(aa_tris.len(), 10);
    let has_full_coverage = aa_tris
        .iter()
        .flatten()
        .any(|v| (*v.coverage() - 1.0).abs() < 1e-5);
    let has_zero_fringe = aa_tris.iter().flatten().any(|v| v.coverage().abs() < 1e-5);
    assert!(has_full_coverage);
    assert!(has_zero_fringe);
    for tri in &aa_tris {
        for v in tri {
            assert!(v.pos()[0].is_finite() && v.pos()[1].is_finite());
        }
    }
    Ok(())
}

#[test]
fn stroke_aa_mesh_tessellates_miter_bevel_and_round_joins_with_aa_fringes()
-> Result<(), Box<dyn std::error::Error>> {
    let triangle = vec![[0.0, 0.0], [60.0, 0.0], [30.0, 45.0]];
    let transparent_fill = Rgba::new(Color::rgb(0, 0, 0), 0);

    for join in [LineJoin::Miter, LineJoin::Bevel, LineJoin::Round] {
        let stroke = PathStroke::new(Color::rgb(255, 120, 40).into(), 4.0)
            .with_join(join)
            .with_cap(LineCap::Round)
            .with_miter_limit(4.0);
        assert_eq!(stroke.join(), join);
        assert_eq!(stroke.cap(), LineCap::Round);

        let path = PathPrim::new(triangle.clone(), transparent_fill)
            .ok_or("tri")?
            .with_stroke(stroke);
        let mesh = path.stroke_aa_triangles(1.0);
        // Each edge emits core (2 tris) + inner AA fringe (2 tris) + outer AA fringe (2 tris) + joins.
        assert!(
            mesh.len() >= 18,
            "join {join:?} produced too few triangles: {}",
            mesh.len()
        );
        let has_core = mesh
            .iter()
            .flatten()
            .any(|v| (*v.coverage() - 1.0).abs() < 1e-5);
        let has_outer_aa = mesh.iter().flatten().any(|v| v.coverage().abs() < 1e-5);
        assert!(has_core && has_outer_aa);
        for tri in &mesh {
            for v in tri {
                assert!(v.pos()[0].is_finite() && v.pos()[1].is_finite());
            }
        }
    }
    // Round joins emit more corner arc triangles than Bevel joins.
    let bevel = PathPrim::new(triangle.clone(), transparent_fill)
        .ok_or("b")?
        .with_stroke(
            PathStroke::new(Color::rgb(255, 255, 255).into(), 6.0).with_join(LineJoin::Bevel),
        )
        .stroke_aa_triangles(1.0);
    let round = PathPrim::new(triangle, transparent_fill)
        .ok_or("r")?
        .with_stroke(
            PathStroke::new(Color::rgb(255, 255, 255).into(), 6.0).with_join(LineJoin::Round),
        )
        .stroke_aa_triangles(1.0);
    assert!(round.len() > bevel.len());
    Ok(())
}
