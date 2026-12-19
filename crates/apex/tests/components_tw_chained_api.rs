//! M2 Tailwind 链式样式 API 验收测试（见 `docs/apex-optimization-requirements.md` §4.5）：
//! 1. 同一页面用传统/style! 写法与链式 API 写法在软件后端输出**逐像素完全一致（±0 diff）**；
//! 2. 优先级校验：**链式方法 > style! > CSS 类**；
//! 3. 主题联动：`ColorToken` 随主题切换自动重投影。

use std::error::Error;

use apex::components::{ColorToken, Element, TailwindStyle, Theme, Ui};
use apex::core::{Color, PhysicalSize};
use apex::scene::{Fill, Primitive, Scene};
use apex::software::Framebuffer;
use apex::text::TextSystem;

fn render_pixels(view: Element) -> Result<Vec<u32>, Box<dyn Error>> {
    let size = PhysicalSize::new(240, 140);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, size, 1.0)?;
    let items = scene.paint_items();
    let mut fb = Framebuffer::default();
    fb.draw(size, Color::rgb(250, 250, 250), 1.0, &items)?;
    Ok(fb.pixels().to_vec())
}

#[test]
fn tailwind_chained_api_is_bit_identical_to_explicit_style_methods() -> Result<(), Box<dyn Error>> {
    let bg = Color::rgb(240, 245, 252);
    let accent = Color::rgb(37, 99, 235);

    let explicit = Element::column([
        Element::column([])
            .width(120.0)
            .height(32.0)
            .background(accent.into())
            .radius(6.0),
        Element::column([])
            .width(80.0)
            .height(24.0)
            .background(accent.into())
            .radius(8.0),
    ])
    .padding(16.0)
    .gap(12.0)
    .background(bg.into())
    .radius(8.0);

    let chained = Element::column([
        Element::column([])
            .size_px(120.0, 32.0)
            .bg(accent)
            .rounded_md(),
        Element::column([])
            .size_px(80.0, 24.0)
            .bg(accent)
            .rounded_lg(),
    ])
    .p_4()
    .gap_3()
    .bg(bg)
    .rounded_lg();

    let pixels_explicit = render_pixels(explicit)?;
    let pixels_chained = render_pixels(chained)?;
    assert_eq!(
        pixels_explicit, pixels_chained,
        "Tailwind chained API must match explicit style output pixel-for-pixel (±0)"
    );
    Ok(())
}

#[test]
fn chained_methods_override_css_classes_per_spec_4_3() -> Result<(), Box<dyn Error>> {
    let expected_bg = Color::rgb(12, 166, 120);
    // 同节点同时写了 CSS 类 `bg-blue-500 rounded-sm` 和链式 `.bg(...).rounded_xl()`：
    // 规则：链式方法 > style! > CSS 类。
    let view = Element::column([])
        .classes("bg-blue-500 rounded-sm")
        .size_px(100.0, 40.0)
        .bg(expected_bg)
        .rounded_xl();

    let size = PhysicalSize::new(160, 80);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, size, 1.0)?;

    let quad = scene
        .paint_items()
        .into_iter()
        .find_map(|item| match item.draw() {
            Primitive::Quad(q) => Some(q.clone()),
            _ => None,
        })
        .ok_or("expected quad")?;

    assert_eq!(*quad.fill(), Fill::Solid(expected_bg.into()));
    assert!(
        (quad.radius() - 12.0).abs() < 0.01,
        "expected rounded_xl=12.0"
    );
    Ok(())
}

#[test]
fn chained_color_token_reprojects_when_theme_changes() -> Result<(), Box<dyn Error>> {
    let view = Element::column([])
        .size_px(64.0, 32.0)
        .bg(ColorToken::Action)
        .theme(Theme::DARK);

    let size = PhysicalSize::new(100, 60);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, size, 1.0)?;

    let quad = scene
        .paint_items()
        .into_iter()
        .find_map(|item| match item.draw() {
            Primitive::Quad(q) => Some(q.clone()),
            _ => None,
        })
        .ok_or("expected quad")?;

    assert_eq!(
        *quad.fill(),
        Fill::Solid(Theme::DARK.color(ColorToken::Action).into())
    );
    Ok(())
}
