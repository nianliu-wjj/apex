//! CSS 变换在真实绘制中的效果：`translate` / `scale` 必须改变像素位置与覆盖范围。

use apex_components::{Element, Ui};
use apex_core::{Color, PhysicalSize};
use apex_text::TextSystem;

const WHITE: fn() -> Color = || Color::rgb(255, 255, 255);

/// 渲染一个 40×40 红色方块（左上角），返回 200×200 的像素缓冲。
fn render(classes: &str) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let mut scene = apex_scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let box_classes = format!("bg-red-500 {classes}").trim().to_owned();
    ui.set_view(
        &mut scene,
        Element::stack([
            Element::row([]).width(200.0).height(200.0),
            Element::row([Element::row([])
                .width(40.0)
                .height(40.0)
                .classes(box_classes)
                .key("box")]),
        ])
        .width(200.0)
        .height(200.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 200), 1.0)?;
    let mut items = Vec::new();
    scene.collect_paint_items(&mut items);
    let mut fb = apex_software::Framebuffer::default();
    fb.draw(PhysicalSize::new(200, 200), WHITE(), 1.0, &items)?;
    Ok(fb.pixels().to_vec())
}

fn ink(pixels: &[u32]) -> usize {
    let white = WHITE().rgb32();
    pixels.iter().filter(|&&pixel| pixel != white).count()
}

/// 左半边 (x<100) 的非白像素数。
fn left_half_ink(pixels: &[u32]) -> usize {
    let white = WHITE().rgb32();
    (0..200)
        .flat_map(|y| (0..100).map(move |x| (x, y)))
        .filter(|&(x, y)| pixels[y * 200 + x] != white)
        .count()
}

#[test]
fn baseline_renders_a_visible_box() -> Result<(), Box<dyn std::error::Error>> {
    let still = render("")?;
    assert!(
        ink(&still) > 1000,
        "baseline box must paint pixels, got {}",
        ink(&still)
    );
    Ok(())
}

#[test]
fn translate_moves_the_painted_box() -> Result<(), Box<dyn std::error::Error>> {
    let still = render("")?;
    let moved = render("translate-x-20")?;
    assert!(
        left_half_ink(&still) > left_half_ink(&moved),
        "translate-x-20 (80px) must move the box out of the left half: {} vs {}",
        left_half_ink(&still),
        left_half_ink(&moved)
    );
    Ok(())
}

#[test]
fn scale_grows_the_painted_area() -> Result<(), Box<dyn std::error::Error>> {
    let still = render("")?;
    let bigger = render("scale-200")?;
    assert!(
        ink(&bigger) > ink(&still),
        "scale-200 must increase the painted area: {} vs {}",
        ink(&still),
        ink(&bigger)
    );
    Ok(())
}
