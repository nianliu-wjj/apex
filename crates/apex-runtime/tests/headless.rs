//! Deterministic frame lifecycle without a native event loop.

use apex_runtime::{Color, HeadlessWindow, PhysicalSize};
use apex_software::FramebufferError;

#[test]
fn first_frame_resize_and_batching_do_not_create_idle_frames() -> Result<(), FramebufferError> {
    let size = PhysicalSize {
        width: 2,
        height: 3,
    };
    let blue = Color {
        red: 0,
        green: 0,
        blue: 255,
    };
    let mut window = HeadlessWindow::new(size, blue);
    assert!(window.render()?);
    assert_eq!(window.pixels(), &[255; 6]);
    for _ in 0..10_000 {
        assert!(!window.render()?);
    }
    assert_eq!(window.stats().frames(), 1);
    window.set_background(Color::default());
    window.set_background(blue);
    window.resize(PhysicalSize {
        width: 1,
        height: 2,
    });
    assert!(window.render()?);
    assert_eq!(window.pixels(), &[255; 2]);
    window.resize(PhysicalSize::default());
    assert!(!window.render()?);
    assert!(window.pixels().is_empty());
    assert_eq!(window.stats().frames(), 2);
    assert_eq!(window.stats().gpu_submissions(), 0);
    Ok(())
}
