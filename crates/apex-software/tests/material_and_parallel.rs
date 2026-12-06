//! Tests for software callback execution, deterministic screen-capture-free backdrop materials,
//! and striped parallel CPU rasterization equivalence.

use std::sync::Arc;

use apex_core::{Color, PhysicalSize, Rect, Rgba};
use apex_scene::{CallbackPrimitive, Fill, Node, Quad, Scene};
use apex_software::{Framebuffer, MaterialKind, MaterialSurfaceParams, render_material_backdrop};

#[test]
fn software_callback_primitive_executes_in_painter_order() -> Result<(), Box<dyn std::error::Error>>
{
    let mut scene = Scene::default();
    let bounds = Rect::from_xywh(4.0, 4.0, 12.0, 12.0).ok_or("bounds")?;
    let custom = CallbackPrimitive::new(1, bounds).with_software_draw(Arc::new(
        |pixels, size, _scale, clip| {
            let [l, t, r, b] = clip.edges();
            let stride = *size.width() as usize;
            for y in (t as usize)..(b as usize).min(*size.height() as usize) {
                for x in (l as usize)..(r as usize).min(stride) {
                    pixels[y * stride + x] = Color::rgb(0, 255, 128).rgb32();
                }
            }
        },
    ));
    scene.insert(None, Node::default().with_draw(Some(custom.into())))?;

    let mut fb = Framebuffer::default();
    fb.draw(
        PhysicalSize::new(32, 32),
        Color::rgb(0, 0, 0),
        1.0,
        &scene.paint_items(),
    )?;
    assert_eq!(fb.pixels()[8 * 32 + 8], Color::rgb(0, 255, 128).rgb32());
    assert_eq!(fb.pixels()[0], Color::rgb(0, 0, 0).rgb32());
    Ok(())
}

#[test]
fn deterministic_software_materials_are_opaque_stable_and_focus_sensitive() {
    let size = PhysicalSize::new(64, 48);
    let focused_mica = MaterialSurfaceParams::new(MaterialKind::Mica)
        .with_tint(Color::rgb(240, 244, 250))
        .with_focused(true);
    let unfocused_mica = focused_mica.with_focused(false);

    let a1 = render_material_backdrop(size, focused_mica);
    let a2 = render_material_backdrop(size, focused_mica);
    let b = render_material_backdrop(size, unfocused_mica);
    assert_eq!(a1.len(), 64 * 48);
    // 确定性软件材质无随机抖动：连续两帧完全逐像素一致。
    assert_eq!(a1, a2);
    // 失焦 Mica 发生可分辨变化。
    assert_ne!(a1, b);

    for kind in [
        MaterialKind::MicaAlt,
        MaterialKind::Acrylic,
        MaterialKind::Glass,
        MaterialKind::Smoke,
    ] {
        let buf = render_material_backdrop(size, MaterialSurfaceParams::new(kind));
        assert_eq!(buf.len(), 64 * 48);
        assert!(buf.iter().all(|&px| (px >> 24) == 0));
    }
}

#[test]
fn parallel_striped_raster_matches_single_threaded_bit_for_bit()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    for i in 0..40 {
        let x = (i % 8) as f32 * 40.0 + 4.0;
        let y = (i / 8) as f32 * 44.0 + 4.0;
        let rect = Rect::from_xywh(x, y, 36.0, 36.0).ok_or("rect")?;
        let quad = Quad::new(
            rect,
            Fill::Solid(Rgba::new(Color::rgb((i * 5) as u8, 120, 210), 220)),
        )
        .rounded(6.0)
        .feathered(2.0);
        scene.insert(None, Node::default().with_draw(Some(quad.into())))?;
    }
    let items = scene.paint_items();
    let size = PhysicalSize::new(360, 260);
    let bg = Color::rgb(16, 20, 28);

    let mut serial = Framebuffer::default();
    serial.draw(size, bg, 1.0, &items)?;
    let mut parallel = Framebuffer::default();
    parallel.draw_parallel(size, bg, 1.0, &items, 4)?;
    assert_eq!(serial.pixels(), parallel.pixels());
    Ok(())
}
