//! 端到端验证运行时 CSS `StyleEngine` 真正参与 `Ui` 的布局与像素绘制（P1-1）。

use apex::components::css::StyleEngine;
use apex::components::{Element, PointerInput, Ui};
use apex::core::{Color, PhysicalSize, Point, Rgba};
use apex::runtime::HeadlessWindow;
use apex::text::TextSystem;

#[test]
fn runtime_css_participates_in_layout_paint_hover_and_priority()
-> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(
        ".card { width: 140px; height: 60px; padding: 12px; background: #ff0000; border-radius: 0px; } \
         .card:hover { background: #00ff00; } \
         .alt { width: 180px; height: 48px; background: #0000ff; }",
    )?;
    let size = PhysicalSize::new(300, 200);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let mut ui = Ui::new(window.scene_mut(), TextSystem::without_system_fonts())?;
    ui.set_style_engine(Some(engine));

    // 1. CSS 控制布局宽高与背景绘制。
    ui.set_view(
        window.scene_mut(),
        Element::text("hi").classes("card").key("card"),
    )?;
    ui.sync(window.scene_mut(), size, 1.0)?;

    let id = ui.find_by_key("card").ok_or("card not mounted")?;
    let [w, h] = ui.bounds(id).ok_or("card did not lay out")?.size();
    assert!((w - 140.0).abs() < 1.5, "CSS width expected 140, got {w}");
    assert!((h - 60.0).abs() < 1.5, "CSS height expected 60, got {h}");

    assert!(window.render()?);
    let pixel_at = |pixels: &[u32], x: usize, y: usize| pixels[y * 300 + x];
    assert_eq!(
        pixel_at(window.pixels(), 4, 4),
        0x00ff_0000,
        "card background must be red from StyleEngine"
    );

    // 2. `:hover` 伪类在指针移入后直接触发重绘变为绿色（无需重建视图）。
    ui.pointer_input(PointerInput::Move, Some(Point::new(40.0, 20.0)))?;
    ui.sync(window.scene_mut(), size, 1.0)?;
    assert!(window.render()?);
    assert_eq!(
        pixel_at(window.pixels(), 4, 4),
        0x0000_ff00,
        "hover pseudo-class must repaint card green"
    );

    // 3. 动态切换 class 到 `.alt`，布局尺寸与像素颜色同步变化。
    ui.pointer_input(PointerInput::Move, None)?;
    ui.set_view(
        window.scene_mut(),
        Element::text("hi").classes("alt").key("card"),
    )?;
    ui.sync(window.scene_mut(), size, 1.0)?;
    let id = ui.find_by_key("card").ok_or("alt card not mounted")?;
    let [w2, h2] = ui.bounds(id).ok_or("alt card bounds")?.size();
    assert!((w2 - 180.0).abs() < 1.5, "alt width expected 180, got {w2}");
    assert!((h2 - 48.0).abs() < 1.5, "alt height expected 48, got {h2}");
    assert!(window.render()?);
    assert_eq!(pixel_at(window.pixels(), 4, 4), 0x0000_00ff);

    // 4. 显式内联 API 优先级高于 CSS 类（inline > CSS class）。
    ui.set_view(
        window.scene_mut(),
        Element::text("hi")
            .classes("card")
            .background(Rgba::new(Color::rgb(16, 32, 48), 255))
            .key("card"),
    )?;
    ui.sync(window.scene_mut(), size, 1.0)?;
    assert!(window.render()?);
    assert_eq!(
        pixel_at(window.pixels(), 4, 4),
        0x0010_2030,
        "inline background() must override runtime CSS class"
    );
    Ok(())
}
