//! Affine composition and coordinate mapping.

extern crate apex as apex_base;
use apex_base::canvas::Transform2D;

#[test]
fn affine_chain_applies_operations_in_call_order() {
    let shift = Transform2D::translate(5.0, -2.0);
    let stretch = Transform2D::scale(2.0, 3.0);
    assert_eq!(shift.then(stretch).apply(1.0, 4.0), (12.0, 6.0));
    assert_eq!(stretch.then(shift).apply(1.0, 4.0), (7.0, 10.0));
    assert_eq!(
        Transform2D::default().then(shift).elements(),
        shift.elements()
    );
    let (x, y) = Transform2D::rotate(std::f32::consts::FRAC_PI_2)
        .then(shift)
        .apply(2.0, 3.0);
    assert!((x - 2.0).abs() < 1e-5 && y.abs() < 1e-5);
}
