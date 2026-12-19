//! Integration tests for Mobile (iOS/Android) & Web (rAF/Canvas2D/WebGPU) host delivery bridges,
//! SafeAreaInsets, SoftKeyboardState, and multi-touch gesture recognition.

use apex::app::{
    AndroidHostBridge, IosHostBridge, MobileGesture, SafeAreaInsets, SoftKeyboardState,
    TouchContact, TouchGestureRecognizer, WebCanvasBridge,
};
use apex::components::Element;
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::PlatformTouchPhase;

#[test]
fn web_ios_and_android_bridges_drive_frames_export_rgba8_and_track_safe_areas()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Web Canvas2D / WebGPU rAF bridge.
    let g_web = Reactive::default();
    let count = g_web.signal(0u32);
    let mut web = WebCanvasBridge::new(
        PhysicalSize::new(320, 180),
        2.0,
        Color::rgb(20, 30, 40),
        g_web,
        {
            let count = count.clone();
            move || Element::text(format!("Web frame {}", count.get()))
        },
    );
    let t1 = web.on_animation_frame(16.66)?;
    assert!(t1.rendered());
    // Idle rAF tick produces zero frames.
    let t2 = web.on_animation_frame(33.33)?;
    assert!(!t2.rendered());
    let rgba = web.export_rgba8_bytes();
    assert_eq!(rgba.len(), 320 * 180 * 4);
    assert_eq!(rgba[3], 255); // opaque alpha channel

    // 2. iOS CADisplayLink bridge with notch SafeArea & virtual keyboard.
    let mut ios = IosHostBridge::new(
        PhysicalSize::new(390, 844),
        3.0,
        Color::rgb(255, 255, 255),
        Reactive::default(),
        || Element::text("iOS View"),
    );
    ios.set_safe_area(SafeAreaInsets::with_all(59.0, 0.0, 34.0, 0.0));
    ios.set_keyboard(SoftKeyboardState::with_all(true, 336.0));
    assert_eq!(*ios.safe_area().top(), 59.0);
    assert!(ios.keyboard().is_visible());
    assert_eq!(*ios.keyboard().height_logical(), 336.0);
    assert!(ios.on_display_link(0.016)?.rendered());
    assert!(!ios.on_display_link(0.032)?.rendered());

    // 3. Android Choreographer vsync bridge + 2-finger pinch gesture recognition.
    let mut android = AndroidHostBridge::new(
        PhysicalSize::new(412, 915),
        2.625,
        Color::rgb(18, 18, 18),
        Reactive::default(),
        || Element::text("Android View"),
    );
    assert!(android.on_vsync_nanos(16_666_667)?.rendered());

    let mut recognizer = TouchGestureRecognizer::default();
    assert_eq!(
        recognizer.on_touch(TouchContact::with_all(
            1,
            PlatformTouchPhase::Started,
            Point::new(100.0, 100.0)
        )),
        None
    );
    assert_eq!(
        recognizer.on_touch(TouchContact::with_all(
            2,
            PlatformTouchPhase::Started,
            Point::new(200.0, 100.0)
        )),
        None
    );
    // Spread fingers from distance 100 -> 200 (scale = 2.0).
    let gesture = recognizer.on_touch(TouchContact::with_all(
        2,
        PlatformTouchPhase::Moved,
        Point::new(300.0, 100.0),
    ));
    match gesture {
        Some(MobileGesture::Pinch { scale, .. }) => assert!((scale - 2.0).abs() < 0.05),
        other => return Err(format!("expected Pinch(2.0), got {other:?}").into()),
    }
    Ok(())
}
