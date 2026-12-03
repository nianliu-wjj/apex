use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, TouchPhase};

use super::*;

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
        Some(Event::Scroll(ScrollDelta::Pixels(Point {
            x: 10.0,
            y: -5.0
        })))
    );
    let pointer = WindowEvent::CursorMoved {
        device_id,
        position: PhysicalPosition::new(20.0, -10.0),
    };
    assert_eq!(
        normalize(pointer, 2.0),
        Some(Event::PointerMoved(Point { x: 10.0, y: -5.0 }))
    );
    let wheel = WindowEvent::MouseWheel {
        device_id,
        delta: MouseScrollDelta::LineDelta(3.0, -2.0),
        phase: TouchPhase::Moved,
    };
    assert_eq!(
        normalize(wheel, 2.0),
        Some(Event::Scroll(ScrollDelta::Lines(Point { x: 3.0, y: -2.0 })))
    );
}
