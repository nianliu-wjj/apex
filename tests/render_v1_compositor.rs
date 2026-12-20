//! V1 tests for `apex-render` Compositor (16 blend modes mapped to wgpu BlendState,
//! bounded offscreen pool <= 8 layers / <= 4K, and deterministic software layer compositing).

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize, Rect, Rgba};
use apex_base::scene::{BlendMode, Fill, LayerSpec, Node, Quad, Scene, ShadowQuad};
use apex_render::render::{Compositor, blend_state_for};
use apex_render::software::Framebuffer;

#[test]
fn compositor_maps_all_16_blend_modes_enforces_pool_limits_and_composites_opacity()
-> Result<(), Box<dyn std::error::Error>> {
    for mode in BlendMode::ALL {
        let _state = blend_state_for(mode);
    }

    let mut comp = Compositor::new();
    let l1 = comp.acquire_offscreen_slot(PhysicalSize::new(256, 256))?;
    assert_eq!(comp.active_slot_count(), 1);
    comp.release_offscreen_slot(l1);
    assert_eq!(comp.active_slot_count(), 0);
    // 超过 4096 纹理尺寸上限必须拒绝。
    assert!(
        comp.acquire_offscreen_slot(PhysicalSize::new(8192, 256))
            .is_err()
    );

    // 确定性软件合成：50% 组透明层 + Multiply 混合结果与底层背景可分辨混合。
    let mut dst = vec![Color::rgb(200, 200, 200).rgb32(); 16];
    let src = vec![Color::rgb(100, 50, 20).rgb32(); 16];
    comp.composite_software_layer(
        &mut dst,
        &src,
        PhysicalSize::new(4, 4),
        LayerSpec::new()
            .with_opacity(0.5)
            .with_blend(BlendMode::Multiply),
    );
    assert_ne!(dst[0], Color::rgb(200, 200, 200).rgb32());
    assert_ne!(dst[0], Color::rgb(100, 50, 20).rgb32());

    // 同时验证 ShadowQuad 在软件后端光栅化生效并向周围平滑衰减。
    let mut scene = Scene::default();
    let box_rect = Rect::from_xywh(16.0, 16.0, 24.0, 24.0).ok_or("box")?;
    scene.insert_shadow(
        None,
        ShadowQuad::new(box_rect, Rgba::new(Color::rgb(0, 0, 0), 160))
            .with_radius(4.0)
            .with_blur(6.0)
            .with_offset([0.0, 2.0]),
    )?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(box_rect, Fill::Solid(Color::rgb(255, 255, 255).into()))
                .rounded(4.0)
                .into(),
        )),
    )?;
    let mut fb = Framebuffer::default();
    fb.draw(
        PhysicalSize::new(64, 64),
        Color::rgb(240, 244, 248),
        1.0,
        &scene.paint_items(),
    )?;
    // 卡片下方偏移 2px 处应被阴影压暗，远端背景保持原色。
    assert_ne!(fb.pixels()[42 * 64 + 28], Color::rgb(240, 244, 248).rgb32());
    assert_eq!(fb.pixels()[0], Color::rgb(240, 244, 248).rgb32());
    Ok(())
}
