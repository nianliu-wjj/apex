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

#[test]
fn retained_scene_changes_are_visible_headlessly_and_idle_is_free()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_core::Rect;
    use apex_scene::{Fill, Node, Quad};

    let mut window = HeadlessWindow::new(
        PhysicalSize {
            width: 3,
            height: 1,
        },
        Color::default(),
    );
    let rect = Rect::from_xywh(1.0, 0.0, 1.0, 1.0).ok_or("test bounds")?;
    let red = Color {
        red: 255,
        green: 0,
        blue: 0,
    };
    let node = window.scene_mut().insert(
        None,
        Node {
            draw: Some(Quad::new(rect, Fill::Solid(red.into())).into()),
            ..Node::default()
        },
    )?;
    assert!(window.render()?);
    assert_eq!(window.pixels(), [0, red.rgb32(), 0]);
    assert!(!window.render()?);
    window.scene_mut().remove(node)?;
    assert!(window.render()?);
    assert_eq!(window.pixels(), [0, 0, 0]);
    assert_eq!(window.stats().frames(), 2);
    Ok(())
}
