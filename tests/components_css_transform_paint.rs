//! CSS 变换在真实绘制中的效果：`translate` / `scale` 必须改变像素位置与覆盖范围。

use apex::components::{Element, Ui};
use apex::core::{Color, PhysicalSize};
use apex::text::TextSystem;

const WHITE: fn() -> Color = || Color::rgb(255, 255, 255);

/// 渲染一个 40×40 红色方块（左上角），返回 200×200 的像素缓冲。
fn render(classes: &str) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let mut scene = apex::scene::Scene::default();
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
    let mut fb = apex::software::Framebuffer::default();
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

#[test]
fn grayscale_filter_removes_color_from_the_painted_box() -> Result<(), Box<dyn std::error::Error>> {
    let colored = render("")?;
    let gray = render("grayscale")?;
    // 红色方块经过灰度后 R≈G≈B，通道差应显著变小。
    let max_channel_spread = |pixels: &[u32]| -> u32 {
        let white = WHITE().rgb32();
        pixels
            .iter()
            .filter(|&&pixel| pixel != white)
            .map(|&pixel| {
                let r = (pixel >> 16) & 0xFF;
                let g = (pixel >> 8) & 0xFF;
                let b = pixel & 0xFF;
                r.max(g).max(b) - r.min(g).min(b)
            })
            .max()
            .unwrap_or(0)
    };
    assert!(
        max_channel_spread(&colored) > 100,
        "baseline red box should be saturated, got {}",
        max_channel_spread(&colored)
    );
    assert!(
        max_channel_spread(&gray) < 20,
        "grayscale must collapse the channel spread, got {}",
        max_channel_spread(&gray)
    );
    Ok(())
}

#[test]
fn brightness_filter_changes_the_painted_box() -> Result<(), Box<dyn std::error::Error>> {
    let dim = render("brightness-50")?;
    let normal = render("")?;
    let luma = |pixels: &[u32]| -> u64 {
        let white = WHITE().rgb32();
        pixels
            .iter()
            .filter(|&&pixel| pixel != white)
            .map(|&pixel| u64::from((pixel >> 16) & 0xFF))
            .sum()
    };
    assert!(
        luma(&dim) < luma(&normal),
        "brightness-50 must darken the box: {} vs {}",
        luma(&dim),
        luma(&normal)
    );
    Ok(())
}
