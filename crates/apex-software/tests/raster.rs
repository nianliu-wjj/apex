//! Pixel fixtures for the backend-independent scene contract.

use apex_core::{Color, PhysicalSize, Rect, Rgba};
use apex_scene::{Fill, Node, Quad, Scene};
use apex_software::{Framebuffer, FramebufferError};

const WHITE: Color = Color {
    red: 255,
    green: 255,
    blue: 255,
};
const BLACK: Color = Color {
    red: 0,
    green: 0,
    blue: 0,
};

#[test]
fn rounded_rectangle_golden_preserves_sdf_antialiasing() -> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(1.0, 1.0, 4.0, 4.0).ok_or("quad bounds")?;
    let mut scene = Scene::default();
    scene.insert(
        None,
        Node {
            draw: Some(
                Quad::new(rect, Fill::Solid(WHITE.into()))
                    .rounded(2.0)
                    .into(),
            ),
            ..Node::default()
        },
    )?;
    let mut framebuffer = Framebuffer::default();
    framebuffer.draw(
        PhysicalSize {
            width: 6,
            height: 6,
        },
        BLACK,
        1.0,
        &scene.paint_items(),
    )?;
    // sRGB encodings of linear coverage at distances sqrt(4.5) - 2 and sqrt(2.5) - 2.
    let golden = [
        0, 0, 0, 0, 0, 0, 0, 165, 246, 246, 165, 0, 0, 246, 255, 255, 246, 0, 0, 246, 255, 255,
        246, 0, 0, 165, 246, 246, 165, 0, 0, 0, 0, 0, 0, 0,
    ]
    .map(|v| v * 0x010101);
    assert_eq!(framebuffer.pixels(), golden);
    Ok(())
}

#[test]
fn gradients_blend_in_linear_light_and_keep_clipping_at_hidpi()
-> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(0.0, 0.0, 2.0, 1.0).ok_or("quad bounds")?;
    let clip = Rect::from_xywh(0.5, 0.0, 1.0, 1.0).ok_or("clip bounds")?;
    let mut scene = Scene::default();
    let root = scene.insert(
        None,
        Node {
            clip: Some(clip),
            ..Node::default()
        },
    )?;
    let layer = scene.insert(
        Some(root),
        Node {
            draw: Some(
                Quad::new(
                    rect,
                    Fill::Vertical {
                        top: BLACK.into(),
                        bottom: WHITE.into(),
                    },
                )
                .into(),
            ),
            ..Node::default()
        },
    )?;
    let mut framebuffer = Framebuffer::default();
    let size = PhysicalSize {
        width: 4,
        height: 2,
    };
    framebuffer.draw(size, BLACK, 2.0, &scene.paint_items())?;
    assert_eq!(
        framebuffer.pixels(),
        [0, 0x89_8989, 0x89_8989, 0, 0, 0xe1_e1e1, 0xe1_e1e1, 0]
    );
    scene.update(
        layer,
        Node {
            draw: Some(
                Quad::new(
                    rect,
                    Fill::Solid(Rgba {
                        color: WHITE,
                        alpha: 128,
                    }),
                )
                .into(),
            ),
            ..Node::default()
        },
    )?;
    framebuffer.draw(size, BLACK, 2.0, &scene.paint_items())?;
    assert_eq!(
        framebuffer.pixels(),
        [0, 0xbc_bcbc, 0xbc_bcbc, 0, 0, 0xbc_bcbc, 0xbc_bcbc, 0]
    );
    assert!(matches!(
        framebuffer.draw(size, WHITE, f32::NAN, &[]),
        Err(FramebufferError::Scale(_))
    ));
    assert_eq!(framebuffer.pixels()[0], 0);
    Ok(())
}

#[test]
fn feathered_quad_decays_outside_its_bounds() -> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(2.0, 0.0, 4.0, 4.0).ok_or("shadow bounds")?;
    let mut scene = Scene::default();
    scene.insert(
        None,
        Node {
            draw: Some(
                Quad::new(rect, Fill::Solid(WHITE.into()))
                    .feathered(2.0)
                    .into(),
            ),
            ..Node::default()
        },
    )?;
    let mut framebuffer = Framebuffer::default();
    framebuffer.draw(
        PhysicalSize {
            width: 9,
            height: 4,
        },
        BLACK,
        1.0,
        &scene.paint_items(),
    )?;
    let row = &framebuffer.pixels()[18..27];
    assert!(row[0] > 0 && row[1] > row[0] && row[2] > row[1]);
    assert_eq!(row[3], WHITE.rgb32());
    assert_eq!(row[8], 0);
    Ok(())
}

#[test]
fn transparent_framebuffer_keeps_zero_alpha_corners_and_rasterizes_paths()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_scene::{PathPrim, Primitive};

    let size = PhysicalSize {
        width: 32,
        height: 32,
    };
    let bounds = Rect::from_xywh(0.0, 0.0, 32.0, 32.0).ok_or("bounds")?;
    let mut scene = Scene::default();
    scene.insert(
        None,
        Node {
            draw: Some(
                Quad::new(bounds, Fill::Solid(Color::rgb(200, 40, 80).into()))
                    .rounded(12.0)
                    .into(),
            ),
            ..Node::default()
        },
    )?;

    // 验证 docs/notch.md §3.3 验收：离屏透明圆角矩形四角 alpha == 0，中心不透明。
    let mut fb = Framebuffer::default();
    let rgba = fb.draw_transparent(size, 1.0, &scene.paint_items())?;
    assert_eq!(rgba.len(), 32 * 32 * 4);
    let corner_alpha = rgba[3];
    let center_idx = (16 * 32 + 16) * 4;
    assert_eq!(corner_alpha, 0);
    assert_eq!(rgba[center_idx + 3], 255);
    assert_eq!(rgba[center_idx], 200);

    // 验证 Primitive::Path 在软件后端可直接光栅化。
    let tri = PathPrim::new(
        vec![[4.0, 4.0], [28.0, 4.0], [16.0, 28.0]],
        Color::rgb(0, 220, 80).into(),
    )
    .ok_or("tri")?;
    let mut path_scene = Scene::default();
    path_scene.insert(
        None,
        Node {
            draw: Some(Primitive::Path(tri)),
            ..Node::default()
        },
    )?;
    let path_rgba = fb.draw_transparent(size, 1.0, &path_scene.paint_items())?;
    assert_eq!(path_rgba[3], 0);
    assert_eq!(path_rgba[(12 * 32 + 16) * 4 + 3], 255);
    assert_eq!(path_rgba[(12 * 32 + 16) * 4 + 1], 220);
    Ok(())
}
