//! Rounded rectangle and feather parameter normalization.

use apex_core::{Color, Rect};
use apex_scene::{Fill, Quad};

#[test]
fn rounded_and_feathered_values_are_clamped_independently() -> Result<(), Box<dyn std::error::Error>>
{
    let bounds = Rect::from_xywh(0.0, 0.0, 20.0, 10.0).ok_or("bounds")?;
    let fill = Fill::Vertical {
        top: Color::rgb(1, 2, 3).into(),
        bottom: Color::rgb(4, 5, 6).into(),
    };
    let quad = Quad::new(bounds, fill);
    assert_eq!(quad.bounds(), bounds);
    assert_eq!(quad.fill(), fill);
    assert_eq!((quad.radius(), quad.feather()), (0.0, 0.0));
    assert_eq!(quad.rounded(100.0).radius(), 5.0);
    assert_eq!(quad.rounded(2.0).radius(), 2.0);
    assert_eq!(quad.feathered(2.0).feather(), 2.0);
    for invalid in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(quad.rounded(invalid).radius(), 0.0);
        assert_eq!(quad.feathered(invalid).feather(), 0.0);
    }
    Ok(())
}
