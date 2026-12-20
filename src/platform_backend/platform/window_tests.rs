use super::*;

#[test]
fn window_attributes_preserve_title_clamp_extent_and_map_all_levels() {
    let options = WindowOptions::new("Window", 0, 0);
    assert_eq!(options.title(), "Window");
    assert!(options.vsync());
    let attributes = options.attributes();
    assert_eq!(attributes.title, "Window");
    assert_eq!(
        attributes.inner_size,
        Some(LogicalSize::new(1_u32, 1_u32).into())
    );
    assert!(attributes.visible && attributes.decorations && attributes.resizable);
    for level in [
        WindowLevel::Normal,
        WindowLevel::Floating,
        WindowLevel::Status,
        WindowLevel::Modal,
    ] {
        let style = WindowStyle::notch_panel().with_level(level);
        let options = WindowOptions::new("Panel", 20, 30)
            .with_style(style)
            .with_position(10.0, 20.0)
            .with_decorations(false)
            .with_vsync(false)
            .with_overlay_titlebar(true)
            .with_accessibility();
        assert_eq!(options.style(), style);
        assert!(!options.vsync());
        let attributes = options.attributes();
        assert!(!attributes.visible && !attributes.decorations && !attributes.resizable);
        assert!(attributes.transparent);
        assert_eq!(
            attributes.position,
            Some(LogicalPosition::new(10.0, 20.0).into())
        );
        let expected = if level == WindowLevel::Normal {
            WinitWindowLevel::Normal
        } else {
            WinitWindowLevel::AlwaysOnTop
        };
        assert_eq!(attributes.window_level, expected);
    }
}
