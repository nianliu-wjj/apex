//! Tests for interaction primitives: Pressable (long-press + leave-cancel), RovingFocus
//! (single Tab stop arrow navigation), FocusRingSpec, and WCAG 2.1 contrast ratio checks.

use std::time::{Duration, Instant};

use apex::components::{
    FocusRingSpec, PressOutcome, PressableState, RovingFocus, RovingOrientation, contrast_ratio,
    meets_wcag_aa, meets_wcag_aaa,
};
use apex::core::Color;

#[test]
fn pressable_handles_click_leave_cancel_and_long_press() {
    let t0 = Instant::now();
    let mut pressable = PressableState::new(Duration::from_millis(500));

    // 1. 正常短按释放 -> Clicked。
    pressable.on_pointer_down(t0);
    assert!(pressable.is_pressed());
    assert_eq!(
        pressable.on_pointer_up(t0 + Duration::from_millis(80)),
        PressOutcome::Clicked
    );
    assert!(!pressable.is_pressed());

    // 2. 按下后移出组件边界再释放 -> Cancelled（不误触发点击）。
    pressable.on_pointer_down(t0);
    pressable.on_pointer_leave();
    assert!(!pressable.is_pressed());
    assert_eq!(
        pressable.on_pointer_up(t0 + Duration::from_millis(100)),
        PressOutcome::Cancelled
    );

    // 3. 长按超过 500ms -> 触发 LongPressed，松手时不再重复触发 Clicked。
    pressable.on_pointer_down(t0);
    assert!(!pressable.check_long_press(t0 + Duration::from_millis(200)));
    assert!(pressable.check_long_press(t0 + Duration::from_millis(520)));
    assert_eq!(
        pressable.on_pointer_up(t0 + Duration::from_millis(600)),
        PressOutcome::LongPressed
    );
}

#[test]
fn roving_focus_maintains_single_tab_stop_and_wcag_contrast_checks_colors() {
    // 1. RovingFocus：整组仅一个 Tab stop，方向键循环移动，Home/End 跳两端。
    let mut roving = RovingFocus::new(4, RovingOrientation::Horizontal, true);
    assert_eq!(roving.active(), 0);
    assert!(roving.is_tab_stop(0));
    assert!(!roving.is_tab_stop(1));

    assert_eq!(roving.move_prev(), 3);
    assert!(roving.is_tab_stop(3) && !roving.is_tab_stop(0));
    assert_eq!(roving.move_next(), 0);
    assert_eq!(roving.move_last(), 3);
    assert_eq!(roving.move_first(), 0);

    // 2. FocusRing 与 WCAG 2.1 对比度校验。
    let ring = FocusRingSpec::default();
    assert!(ring.width() >= 1.5);

    let black = Color::rgb(0, 0, 0);
    let white = Color::rgb(255, 255, 255);
    let ratio = contrast_ratio(black, white);
    assert!((ratio - 21.0).abs() < 0.05);
    assert!(meets_wcag_aa(black, white, false));
    assert!(meets_wcag_aaa(black, white, false));

    // 低对比灰底灰字不满足 AA 标准。
    let gray_a = Color::rgb(150, 150, 150);
    let gray_b = Color::rgb(170, 170, 170);
    assert!(!meets_wcag_aa(gray_a, gray_b, false));
}
