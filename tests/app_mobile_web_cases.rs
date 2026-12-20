//! Gesture jitter/cancellation and bridge safe-area, keyboard, and pixel exports.
use apex::app::*;
use apex::components::Element;
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::PlatformTouchPhase;

#[test]
fn pan_pinch_and_multitouch_endings_cover_contact_transitions() {
    let mut recognizer = TouchGestureRecognizer::default();
    recognizer.on_touch(TouchContact::with_all(
        1,
        PlatformTouchPhase::Started,
        Point::new(0.0, 0.0),
    ));
    assert_eq!(
        recognizer.on_touch(TouchContact::with_all(
            1,
            PlatformTouchPhase::Moved,
            Point::new(1.0, 2.0)
        )),
        Some(MobileGesture::Pan {
            delta: Point::new(1.0, 2.0)
        })
    );
    recognizer.on_touch(TouchContact::with_all(
        2,
        PlatformTouchPhase::Started,
        Point::new(11.0, 2.0),
    ));
    assert_eq!(
        recognizer.on_touch(TouchContact::with_all(
            2,
            PlatformTouchPhase::Moved,
            Point::new(21.0, 2.0)
        )),
        Some(MobileGesture::Pinch {
            scale: 2.0,
            center: Point::new(11.0, 2.0)
        })
    );
    recognizer.on_touch(TouchContact::with_all(
        3,
        PlatformTouchPhase::Started,
        Point::new(30.0, 2.0),
    ));
    assert!(
        recognizer
            .on_touch(TouchContact::with_all(
                3,
                PlatformTouchPhase::Moved,
                Point::new(31.0, 2.0)
            ))
            .is_none()
    );
    assert!(
        recognizer
            .on_touch(TouchContact::with_all(
                3,
                PlatformTouchPhase::Ended,
                Point::new(31.0, 2.0)
            ))
            .is_none()
    );
    assert!(
        recognizer
            .on_touch(TouchContact::with_all(
                2,
                PlatformTouchPhase::Cancelled,
                Point::new(21.0, 2.0)
            ))
            .is_none()
    );
    assert!(matches!(
        recognizer.on_touch(TouchContact::with_all(
            1,
            PlatformTouchPhase::Ended,
            Point::new(1.0, 2.0)
        )),
        Some(MobileGesture::Tap(_))
    ));
}

#[test]
fn touch_jitter_cancellation_and_bridge_state_are_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    let mut gestures = TouchGestureRecognizer::default();
    assert!(
        gestures
            .on_touch(TouchContact::with_all(
                1,
                PlatformTouchPhase::Started,
                Point::new(0.0, 0.0)
            ))
            .is_none()
    );
    assert!(
        gestures
            .on_touch(TouchContact::with_all(
                1,
                PlatformTouchPhase::Moved,
                Point::new(0.1, 0.1)
            ))
            .is_none()
    );
    assert!(
        gestures
            .on_touch(TouchContact::with_all(
                1,
                PlatformTouchPhase::Cancelled,
                Point::new(0.1, 0.1)
            ))
            .is_none()
    );
    assert!(
        gestures
            .on_touch(TouchContact::with_all(
                2,
                PlatformTouchPhase::Moved,
                Point::new(1.0, 1.0)
            ))
            .is_none()
    );
    gestures.on_touch(TouchContact::with_all(
        2,
        PlatformTouchPhase::Cancelled,
        Point::new(0.0, 0.0),
    ));
    let insets = SafeAreaInsets::with_all(1.0, 2.0, 3.0, 4.0);
    let keyboard = SoftKeyboardState::with_all(true, 20.0);
    let mut web = WebCanvasBridge::new(
        PhysicalSize::new(2, 2),
        1.0,
        Color::rgb(1, 2, 3),
        Reactive::default(),
        || Element::column([]),
    );
    web.set_safe_area(insets);
    web.set_keyboard(keyboard);
    assert_eq!(web.safe_area(), insets);
    assert_eq!(web.keyboard(), keyboard);
    web.on_animation_frame(1.0)?;
    assert_eq!(web.export_rgba8_bytes(), [1, 2, 3, 255].repeat(4));
    web.push_event(HostEvent::Suspend)?;
    assert!(web.on_animation_frame(2.0)?.is_suspended());
    let mut ios = IosHostBridge::new(
        PhysicalSize::new(2, 2),
        1.0,
        Color::rgb(0, 0, 0),
        Reactive::default(),
        || Element::column([]),
    );
    ios.set_safe_area(insets);
    ios.set_keyboard(keyboard);
    assert_eq!(ios.safe_area(), insets);
    assert_eq!(ios.keyboard(), keyboard);
    ios.on_display_link(1.0)?;
    ios.on_touch(TouchContact::with_all(
        1,
        PlatformTouchPhase::Started,
        Point::new(0.0, 0.0),
    ))?;
    assert!(matches!(
        ios.on_touch(TouchContact::with_all(
            1,
            PlatformTouchPhase::Ended,
            Point::new(0.0, 0.0)
        ))?,
        Some(MobileGesture::Tap(_))
    ));
    let mut android = AndroidHostBridge::new(
        PhysicalSize::new(2, 2),
        1.0,
        Color::rgb(0, 0, 0),
        Reactive::default(),
        || Element::column([]),
    );
    android.set_safe_area(insets);
    android.set_keyboard(keyboard);
    assert_eq!(android.safe_area(), insets);
    assert_eq!(android.keyboard(), keyboard);
    android.on_vsync_nanos(1)?;
    android.on_motion_event(TouchContact::with_all(
        1,
        PlatformTouchPhase::Started,
        Point::new(0.0, 0.0),
    ))?;
    assert!(matches!(
        android.on_motion_event(TouchContact::with_all(
            1,
            PlatformTouchPhase::Ended,
            Point::new(0.0, 0.0)
        ))?,
        Some(MobileGesture::Tap(_))
    ));
    Ok(())
}
