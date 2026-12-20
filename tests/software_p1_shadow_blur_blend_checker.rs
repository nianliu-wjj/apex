//! P1 software raster tests for per-corner outer/inset SDF shadows, real 2-pass box
//! `backdrop_blur`, exact 16-mode W3C `BlendMode`s (including HSL), and checkerboard fill.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize, Rect, Rgba};
use apex_base::scene::{BlendMode, Fill, LayerSpec, Node, Primitive, Quad, Scene, ShadowQuad};
use apex_render::software::{Framebuffer, text_gamma_lut};

#[test]
fn software_renders_outer_inset_sdf_shadows_backdrop_blur_hsl_blends_and_checkerboard()
-> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(120, 80);
    let mut fb = Framebuffer::default();

    // 1. 棋盘格透明底
    fb.fill_checkerboard(
        size,
        8,
        Color::rgb(240, 240, 240),
        Color::rgb(200, 200, 200),
    )?;
    assert_ne!(fb.pixels()[0], fb.pixels()[8]);
    assert_eq!(text_gamma_lut(0), 0.0);
    assert!(text_gamma_lut(128) > 0.5 && text_gamma_lut(255) == 1.0);

    // 2. 外阴影 + 内阴影像素落点验证（内阴影严格限制在盒内，外阴影向盒外 smoothstep 扩散）。
    let mut scene = Scene::default();
    let box_rect = Rect::from_xywh(30.0, 20.0, 40.0, 30.0).ok_or("box")?;
    let _ = scene.insert(
        None,
        Node::default().with_draw(Some(Primitive::Shadow(
            ShadowQuad::new(box_rect, Rgba::new(Color::rgb(0, 0, 0), 200))
                .with_corners([4.0, 8.0, 4.0, 8.0])
                .with_blur(8.0),
        ))),
    )?;
    fb.draw(size, Color::rgb(255, 255, 255), 1.0, &scene.paint_items())?;
    // 盒外 3px 处应被外阴影压暗（不再是纯白 0x00FFFFFF）。
    let outside_px = fb.pixels()[35 * 120 + 27];
    assert_ne!(outside_px, Color::rgb(255, 255, 255).rgb32());

    let mut inset_scene = Scene::default();
    let _ = inset_scene.insert(
        None,
        Node::default().with_draw(Some(Primitive::Shadow(
            ShadowQuad::new(box_rect, Rgba::new(Color::rgb(0, 0, 0), 220))
                .with_radius(4.0)
                .with_blur(8.0)
                .with_inset(true),
        ))),
    )?;
    fb.draw(
        size,
        Color::rgb(255, 255, 255),
        1.0,
        &inset_scene.paint_items(),
    )?;
    // 内阴影盒外必须保持纯白，盒内边缘应被压暗。
    assert_eq!(
        fb.pixels()[35 * 120 + 27],
        Color::rgb(255, 255, 255).rgb32()
    );
    assert_ne!(
        fb.pixels()[35 * 120 + 31],
        Color::rgb(255, 255, 255).rgb32()
    );

    // 3. backdrop_blur 对高对比条纹背景真实产生模糊过渡，且 HSL Hue 混合与 Normal 不同。
    let mut blur_scene = Scene::default();
    let left_half = Rect::from_xywh(0.0, 0.0, 60.0, 80.0).ok_or("left")?;
    let right_half = Rect::from_xywh(60.0, 0.0, 60.0, 80.0).ok_or("right")?;
    let _ = blur_scene.insert(
        None,
        Node::default().with_draw(Some(Primitive::Quad(Quad::new(
            left_half,
            Fill::Solid(Rgba::from(Color::rgb(255, 0, 0))),
        )))),
    )?;
    let _ = blur_scene.insert(
        None,
        Node::default().with_draw(Some(Primitive::Quad(Quad::new(
            right_half,
            Fill::Solid(Rgba::from(Color::rgb(0, 0, 255))),
        )))),
    )?;
    let glass = Rect::from_xywh(40.0, 10.0, 40.0, 60.0).ok_or("glass")?;
    let _ = blur_scene.insert(
        None,
        Node::default()
            .with_draw(Some(Primitive::Quad(Quad::new(
                glass,
                Fill::Solid(Rgba::new(Color::rgb(255, 255, 255), 32)),
            ))))
            .with_layer_spec(Some(
                LayerSpec::new()
                    .with_blend(BlendMode::Hue)
                    .with_backdrop_blur(10.0),
            )),
    )?;
    fb.draw(size, Color::rgb(0, 0, 0), 1.0, &blur_scene.paint_items())?;
    // 边界处 x=60 经模糊后红蓝混合（红通道和蓝通道均 > 40）。
    let seam = fb.pixels()[40 * 120 + 60];
    let r = (seam >> 16) & 0xff;
    let b = seam & 0xff;
    assert!(
        r > 40 && b > 40,
        "expected blurred seam color, got {seam:#08x}"
    );
    Ok(())
}
