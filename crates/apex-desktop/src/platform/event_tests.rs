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

#[test]
fn lifecycle_buttons_ime_and_ignored_native_events_are_normalized() {
    for (native, expected) in [
        (WindowEvent::RedrawRequested, Event::Redraw),
        (WindowEvent::CloseRequested, Event::CloseRequested),
        (WindowEvent::Destroyed, Event::CloseRequested),
        (
            WindowEvent::Resized(winit::dpi::PhysicalSize::new(30, 40)),
            Event::Resized(PhysicalSize::new(30, 40)),
        ),
        (WindowEvent::Focused(false), Event::Focused(false)),
        (WindowEvent::Focused(true), Event::Focused(true)),
        (
            WindowEvent::CursorLeft {
                device_id: DeviceId::dummy(),
            },
            Event::PointerLeft,
        ),
        (
            WindowEvent::MouseInput {
                device_id: DeviceId::dummy(),
                state: ElementState::Pressed,
                button: MouseButton::Left,
            },
            Event::PointerButton(MouseButton::Left, ElementState::Pressed),
        ),
        (
            WindowEvent::Ime(Ime::Commit("中文".into())),
            Event::Ime(Ime::Commit("中文".into())),
        ),
        (WindowEvent::Occluded(true), Event::Occluded(true)),
        (WindowEvent::Occluded(false), Event::Occluded(false)),
    ] {
        assert_eq!(normalize(native, 1.0), Some(expected));
    }
    assert_eq!(
        normalize(WindowEvent::ThemeChanged(winit::window::Theme::Dark), 1.0),
        Some(Event::ThemeChanged(crate::platform::OsColorScheme::Dark))
    );
}

#[test]
fn every_native_touch_phase_preserves_id_and_converts_position_to_logical_units() {
    for (native, phase) in [
        (TouchPhase::Started, PlatformTouchPhase::Started),
        (TouchPhase::Moved, PlatformTouchPhase::Moved),
        (TouchPhase::Ended, PlatformTouchPhase::Ended),
        (TouchPhase::Cancelled, PlatformTouchPhase::Cancelled),
    ] {
        let touch = winit::event::Touch {
            device_id: DeviceId::dummy(),
            phase: native,
            location: PhysicalPosition::new(30.0, 60.0),
            force: None,
            id: 7,
        };
        assert_eq!(
            normalize(WindowEvent::Touch(touch), 3.0),
            Some(Event::Touch(TouchInput::with_all(
                7,
                phase,
                Point::new(10.0, 20.0)
            )))
        );
    }
}

#[test]
fn native_modifier_updates_preserve_combinations_and_release() {
    for state in [
        ModifiersState::SHIFT,
        ModifiersState::CONTROL | ModifiersState::ALT,
        ModifiersState::SHIFT | ModifiersState::SUPER,
        ModifiersState::all(),
        ModifiersState::empty(),
    ] {
        assert_eq!(
            normalize(WindowEvent::ModifiersChanged(state.into()), 2.0),
            Some(Event::Modifiers(state))
        );
    }
}

#[test]
fn password_caps_hint_observes_only_matching_ascii_letter_case() {
    use super::observed_letter_case as observe;
    use crate::platform::ModifiersState as Mods;
    assert_eq!(observe("a", "A", Mods::empty()), Some(true));
    assert_eq!(observe("a", "a", Mods::empty()), Some(false));
    assert_eq!(observe("a", "A", Mods::SHIFT), Some(false));
    assert_eq!(observe("a", "a", Mods::SHIFT), Some(true));
    assert_eq!(observe("a", "A", Mods::CONTROL), None);
    assert_eq!(observe("a", "Z", Mods::empty()), None);
    assert_eq!(observe("e", "\u{e9}", Mods::empty()), None);
    assert_eq!(observe("1", "1", Mods::empty()), None);
}

#[test]
fn scale_factor_changes_and_occlusion_transitions_are_normalized_in_order() {
    let device_id = DeviceId::dummy();
    // 模拟 1x -> 2x -> 1.5x -> 1x 多屏混合 DPI 迁移顺序，同时过滤非法缩放值。
    let sequence = [1.0, 2.0, 1.5, 1.0];
    let normalized: Vec<Option<Event>> = sequence.into_iter().map(normalize_scale_factor).collect();
    assert_eq!(
        normalized,
        vec![
            Some(Event::ScaleFactorChanged(1.0)),
            Some(Event::ScaleFactorChanged(2.0)),
            Some(Event::ScaleFactorChanged(1.5)),
            Some(Event::ScaleFactorChanged(1.0)),
        ]
    );
    assert_eq!(normalize_scale_factor(0.0), None);
    assert_eq!(normalize_scale_factor(-2.0), None);
    assert_eq!(normalize_scale_factor(f64::NAN), None);
    assert_eq!(normalize_scale_factor(f64::INFINITY), None);

    // 同一物理坐标在不同 DPI 屏上必须按最新缩放比正确归一化为逻辑坐标。
    let moved = |scale| {
        normalize(
            WindowEvent::CursorMoved {
                device_id,
                position: PhysicalPosition::new(300.0, 150.0),
            },
            scale,
        )
    };
    assert_eq!(
        moved(1.0),
        Some(Event::PointerMoved(Point::new(300.0, 150.0)))
    );
    assert_eq!(
        moved(1.5),
        Some(Event::PointerMoved(Point::new(200.0, 100.0)))
    );
    assert_eq!(
        moved(2.0),
        Some(Event::PointerMoved(Point::new(150.0, 75.0)))
    );

    // 最小化/遮挡与恢复事件必须按序透传。
    assert_eq!(
        normalize(WindowEvent::Occluded(true), 2.0),
        Some(Event::Occluded(true))
    );
    assert_eq!(
        normalize(WindowEvent::Occluded(false), 2.0),
        Some(Event::Occluded(false))
    );
}
