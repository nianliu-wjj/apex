use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, TouchPhase};

use super::*;

#[test]
fn native_window_move_is_forwarded() {
    assert_eq!(
        normalize(WindowEvent::Moved(PhysicalPosition::new(-100, 50)), 2.0),
        Some(Event::Moved)
    );
}

#[test]
fn dpi_conversion_preserves_scroll_units_and_pointer_coordinates() {
    let device_id = DeviceId::dummy();
    let pixel = WindowEvent::MouseWheel {
        device_id,
        delta: MouseScrollDelta::PixelDelta(PhysicalPosition::new(20.0, -10.0)),
        phase: TouchPhase::Moved,
    };
    assert_eq!(
        normalize(pixel, 2.0),
        Some(Event::Scroll(ScrollDelta::Pixels(Point::new(10.0, -5.0))))
    );
    let pointer = WindowEvent::CursorMoved {
        device_id,
        position: PhysicalPosition::new(20.0, -10.0),
    };
    assert_eq!(
        normalize(pointer, 2.0),
        Some(Event::PointerMoved(Point::new(10.0, -5.0)))
    );
    let wheel = WindowEvent::MouseWheel {
        device_id,
        delta: MouseScrollDelta::LineDelta(3.0, -2.0),
        phase: TouchPhase::Moved,
    };
    assert_eq!(
        normalize(wheel, 2.0),
        Some(Event::Scroll(ScrollDelta::Lines(Point::new(3.0, -2.0))))
    );
}

#[test]
fn native_file_drag_preserves_each_path_without_guessing_a_position() {
    let path = PathBuf::from("folder/wind and rain.txt");
    let other = PathBuf::from("folder/#different.txt");
    for (raw, expected) in [
        (
            WindowEvent::HoveredFile(path.clone()),
            Event::FileHovered(path.clone()),
        ),
        (
            WindowEvent::DroppedFile(path.clone()),
            Event::FileDropped(path),
        ),
        (
            WindowEvent::DroppedFile(other.clone()),
            Event::FileDropped(other),
        ),
        (WindowEvent::HoveredFileCancelled, Event::FileHoverCancelled),
    ] {
        assert_eq!(normalize(raw, 2.0), Some(expected));
    }
}
