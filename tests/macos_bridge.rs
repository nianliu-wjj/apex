//! Complete material fallback matrix and portable capability detection.

extern crate apex as apex_desktop;
use apex_desktop::macos::{
    BridgeError, MacCapabilities, ResolvedBackdrop, detect_capabilities, resolve_backdrop,
    screens_or_fallback,
};
use apex_desktop::platform::Backdrop;

#[test]
fn all_material_capability_combinations_follow_accessibility_and_os_fallbacks() {
    for is_mac in [false, true] {
        for vibrancy in [false, true] {
            for glass in [false, true] {
                for reduced in [false, true] {
                    let caps =
                        MacCapabilities::custom(is_mac, vibrancy, glass, true, reduced, true);
                    assert_eq!(
                        (
                            caps.is_macos(),
                            caps.supports_vibrancy(),
                            caps.supports_liquid_glass(),
                            caps.supports_non_activating_panel(),
                            caps.reduce_transparency(),
                            caps.reduce_motion()
                        ),
                        (is_mac, vibrancy, glass, true, reduced, true)
                    );
                    assert_eq!(
                        resolve_backdrop(Backdrop::None, caps),
                        ResolvedBackdrop::SolidFallback
                    );
                    for clear in [false, true] {
                        let expected = if !is_mac || reduced {
                            ResolvedBackdrop::SolidFallback
                        } else if glass {
                            ResolvedBackdrop::LiquidGlass { clear }
                        } else if vibrancy {
                            ResolvedBackdrop::Vibrancy { dark: !clear }
                        } else {
                            ResolvedBackdrop::SolidFallback
                        };
                        assert_eq!(
                            resolve_backdrop(Backdrop::LiquidGlass { clear }, caps),
                            expected
                        );
                        let expected = if is_mac && !reduced && vibrancy {
                            ResolvedBackdrop::Vibrancy { dark: clear }
                        } else {
                            ResolvedBackdrop::SolidFallback
                        };
                        assert_eq!(
                            resolve_backdrop(Backdrop::Vibrancy { dark: clear }, caps),
                            expected
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn portable_detection_and_screen_fallback_produce_usable_descriptors() {
    let caps = detect_capabilities();
    assert_eq!(caps.is_macos(), cfg!(target_os = "macos"));
    let screens = screens_or_fallback();
    assert!(!screens.is_empty());
    if cfg!(target_os = "macos") {
        // macOS 主线程可能返回真实外接/内置显示器几何，校验尺寸与缩放为正值即可。
        for screen in &screens {
            let [w, h] = screen.frame().size();
            assert!(w > 0.0 && h > 0.0);
            assert!(screen.scale() >= 1.0);
        }
    } else {
        assert_eq!(screens.len(), 1);
        assert_eq!(screens[0].frame().size(), [1512.0, 982.0]);
        assert_eq!(screens[0].scale(), 2.0);
        assert!(screens[0].detect_notch_gap().is_none());
        assert_eq!(
            apex_desktop::macos::set_dock_badge(Some("1")),
            Err(BridgeError::UnsupportedPlatform)
        );
    }
    assert!(BridgeError::NoScreens.to_string().contains("no screens"));
    assert!(
        BridgeError::UnsupportedPlatform
            .to_string()
            .contains("macOS")
    );
}
