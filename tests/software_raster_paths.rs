//! Opaque vector rasterization and fractional clip edges.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize, Rect};
use apex_base::scene::{Node, PathPrim, Scene};
use apex_render::software::Framebuffer;

#[test]
fn opaque_triangle_rasterization_and_clipping_match_known_pixels()
-> Result<(), Box<dyn std::error::Error>> {
    let color = Color::rgb(255, 0, 0);
    let path =
        PathPrim::new(vec![[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]], color.into()).ok_or("path")?;
    let mut scene = Scene::default();
    let id = scene.insert(None, Node::default().with_draw(Some(path.clone().into())))?;
    let mut framebuffer = Framebuffer::default();
    let size = PhysicalSize::new(4, 4);
    framebuffer.draw(size, Color::default(), 1.0, &scene.paint_items())?;
    let red = color.rgb32();
    assert_eq!(
        framebuffer.pixels(),
        &[red, red, red, 0, red, red, 0, 0, red, 0, 0, 0, 0, 0, 0, 0]
    );
    let clip = Rect::from_xywh(0.9, 0.9, 3.0, 3.0).ok_or("clip")?;
    scene.update(
        id,
        Node::default()
            .with_draw(Some(path.into()))
            .with_clip(Some(clip)),
    )?;
    framebuffer.draw(size, Color::default(), 1.0, &scene.paint_items())?;
    assert_eq!(
        framebuffer.pixels(),
        &[0, 0, 0, 0, 0, red, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    Ok(())
}
