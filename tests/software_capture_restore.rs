//! `Framebuffer::capture` / `restore`：画完回滚的端到端验证。

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::Rect;
use apex_base::core::{Color, PhysicalSize};
use apex_base::scene::{Fill, Node, Quad, Scene};
use apex_render::software::Framebuffer;

fn scene_with_quad(color: Color) -> Result<Scene, Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let bounds = Rect::from_xywh(0.0, 0.0, 40.0, 40.0).ok_or("bounds")?;
    scene.insert(
        None,
        Node::default().with_draw(Some(Quad::new(bounds, Fill::Solid(color.into())).into())),
    )?;
    Ok(scene)
}

#[test]
fn capture_then_restore_returns_exact_pixels() -> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(40, 40);
    let mut framebuffer = Framebuffer::default();
    let mut items = Vec::new();

    let blue = scene_with_quad(Color::rgb(0, 0, 255))?;
    blue.collect_paint_items(&mut items);
    framebuffer.draw(size, Color::rgb(255, 255, 255), 1.0, &items)?;

    let snapshot = framebuffer.capture();
    assert_eq!(snapshot.size(), size);
    assert_eq!(snapshot.pixels(), framebuffer.pixels());
    assert!(snapshot.bytes() > 0);

    // 破坏性绘制：覆盖成红色。
    items.clear();
    let red = scene_with_quad(Color::rgb(255, 0, 0))?;
    red.collect_paint_items(&mut items);
    framebuffer.draw(size, Color::rgb(255, 0, 0), 1.0, &items)?;
    assert_ne!(framebuffer.pixels(), snapshot.pixels());

    // 还原：像素逐字返回。
    assert!(
        framebuffer.restore(&snapshot),
        "restore must report a change"
    );
    assert_eq!(framebuffer.pixels(), snapshot.pixels());
    assert_eq!(framebuffer.size(), size);
    Ok(())
}

#[test]
fn restoring_an_identical_snapshot_reports_no_change() -> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(16, 16);
    let mut framebuffer = Framebuffer::default();
    framebuffer.clear(size, Color::rgb(10, 20, 30))?;
    let snapshot = framebuffer.capture();
    assert!(
        !framebuffer.restore(&snapshot),
        "identical snapshot must not report a change"
    );
    Ok(())
}

#[test]
fn restore_adopts_the_snapshot_extent() -> Result<(), Box<dyn std::error::Error>> {
    let mut framebuffer = Framebuffer::default();
    framebuffer.clear(PhysicalSize::new(8, 8), Color::rgb(1, 2, 3))?;
    let small = framebuffer.capture();

    framebuffer.clear(PhysicalSize::new(32, 16), Color::rgb(9, 9, 9))?;
    assert_ne!(framebuffer.size(), small.size());

    assert!(framebuffer.restore(&small));
    assert_eq!(framebuffer.size(), PhysicalSize::new(8, 8));
    assert_eq!(framebuffer.pixels(), small.pixels());
    Ok(())
}
