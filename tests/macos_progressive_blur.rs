//! Platform-independent backdrop geometry for macOS notch windows.

extern crate apex as apex_base;
extern crate apex as apex_desktop;
use apex_base::core::Rect;
use apex_desktop::macos::compute_progressive_blur;

#[test]
fn blur_progress_clamps_and_halo_does_not_extend_above_the_notch()
-> Result<(), Box<dyn std::error::Error>> {
    let bounds = Rect::from_xywh(100.0, 20.0, 120.0, 40.0).ok_or("notch bounds")?;
    let closed = compute_progressive_blur(bounds, -1.0, 0.25).ok_or("closed blur")?;
    assert_eq!(closed.blur_radius(), 0.0);
    assert_eq!(closed.window_rect().edges(), [84.0, 20.0, 236.0, 76.0]);
    assert!(
        closed
            .feather_stops()
            .iter()
            .all(|(_, alpha)| *alpha == 0.0)
    );

    let half = compute_progressive_blur(bounds, 0.5, 2.0).ok_or("half blur")?;
    assert_eq!(half.window_rect().edges(), [28.0, 20.0, 292.0, 132.0]);
    assert_eq!(half.blur_radius(), 24.0);
    assert_eq!(
        half.feather_stops(),
        [(0.0, 0.5), (0.35, 0.425), (0.75, 0.175), (1.0, 0.0)]
    );
    assert_eq!(
        compute_progressive_blur(bounds, 8.0, 2.0),
        compute_progressive_blur(bounds, 1.0, 2.0)
    );
    assert!(compute_progressive_blur(bounds, 1.0, f32::MAX).is_none());
    Ok(())
}
