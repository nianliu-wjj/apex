//! Rounded rectangle and feather parameter normalization.

extern crate apex as apex_base;
use apex_base::core::{Color, Rect, Rgba};
use apex_base::scene::{Fill, LinearGradient, Quad};

#[test]
fn rounded_and_feathered_values_are_clamped_independently() -> Result<(), Box<dyn std::error::Error>>
{
    let bounds = Rect::from_xywh(0.0, 0.0, 20.0, 10.0).ok_or("bounds")?;
    let fill = Fill::Vertical {
        top: Color::rgb(1, 2, 3).into(),
        bottom: Color::rgb(4, 5, 6).into(),
    };
    let quad = Quad::new(bounds, fill.clone());
    assert_eq!(quad.bounds(), bounds);
    assert_eq!(quad.fill(), &fill);
    assert_eq!((quad.radius(), quad.feather()), (0.0, 0.0));
    assert_eq!(quad.clone().rounded(100.0).radius(), 5.0);
    assert_eq!(quad.clone().rounded(2.0).radius(), 2.0);
    assert_eq!(quad.clone().feathered(2.0).feather(), 2.0);
    for invalid in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(quad.clone().rounded(invalid).radius(), 0.0);
        assert_eq!(quad.clone().feathered(invalid).feather(), 0.0);
    }
    Ok(())
}

#[test]
fn srgb_gradient_projects_the_box_and_preserves_hard_stops()
-> Result<(), Box<dyn std::error::Error>> {
    let red = Color::rgb(255, 0, 0);
    let blue = Color::rgb(0, 0, 255);
    let stops = [
        (0.0, red.into()),
        (0.25, Rgba::new(red, 0)),
        (0.25, blue.into()),
        (1.0, blue.into()),
    ];
    let gradient = LinearGradient::new(135.0, stops).ok_or("gradient")?;
    let [dx, dy] = gradient.axis([160.0, 48.0]);
    assert!((80.0 * dx + 24.0 * dy - 0.5).abs() < 1e-7);
    assert!((dx - dy).abs() < 1e-8);
    assert_eq!(gradient.srgb_at(-0.5), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(gradient.srgb_at(0.125), [0.5, 0.0, 0.0, 0.5]);
    assert_eq!(gradient.srgb_at(0.25), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(gradient.srgb_at(1.5), [0.0, 0.0, 1.0, 1.0]);
    assert!(LinearGradient::new(f32::NAN, stops).is_none());
    assert!(LinearGradient::new(0.0, stops[..1].iter().copied()).is_none());
    assert!(LinearGradient::new(90.0, stops.into_iter().rev()).is_none());
    assert!(LinearGradient::new(90.0, [(0.0, red.into()), (f32::INFINITY, blue.into())]).is_none());
    assert!(
        LinearGradient::new(90.0, [(-f32::MAX, red.into()), (f32::MAX, blue.into())]).is_none()
    );
    Ok(())
}
