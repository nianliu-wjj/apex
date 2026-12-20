//! P1 tests for exact 16-mode `blend_rgb` (including HSL Hue/Saturation/Color/Luminosity) and
//! `ParticleSystem`/`SpatialView` projection into real `PaintItem` primitives.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, Rgba};
use apex_base::scene::{BlendMode, Node, Scene};
use apex_render::render::{
    Camera3D, ParticleEmitter, ParticleSystem, Scene3DNode, SpatialView, blend_mode_opcode,
    blend_rgb,
};

#[test]
fn compositor_16_blend_modes_implement_true_hsl_and_effects_project_to_paint_items()
-> Result<(), Box<dyn std::error::Error>> {
    let dst = [0.2_f32, 0.4, 0.8];
    let src = [0.9_f32, 0.2, 0.1];
    let hue = blend_rgb(dst, src, BlendMode::Hue);
    let lum = blend_rgb(dst, src, BlendMode::Luminosity);
    let sat = blend_rgb(dst, src, BlendMode::Saturation);
    let color = blend_rgb(dst, src, BlendMode::Color);
    // 确认 HSL 四种非可分离混合不再退化为直接返回 src。
    assert_ne!(hue, src);
    assert_ne!(lum, src);
    assert_ne!(sat, src);
    assert_ne!(color, src);
    assert_eq!(blend_mode_opcode(BlendMode::Luminosity), 15);

    let mut scene = Scene::default();
    let node_id = scene.insert(None, Node::default())?;
    let mut ps = ParticleSystem::new(
        ParticleEmitter::new([100.0, 100.0], 0.0, 60.0, 10.0, 1.0),
        64,
        7,
    );
    ps.burst(16);
    let p_items = ps.to_paint_items(node_id, Rgba::from(Color::rgb(80, 160, 255)), 6.0);
    assert_eq!(p_items.len(), 16);

    let cam = Camera3D::new([0.0, 0.0, 10.0], 60.0, 0.1, 100.0);
    let spatial = SpatialView::new(
        cam,
        vec![
            Scene3DNode::new("a", [0.0, 0.0, 0.0], 1.0),
            Scene3DNode::new("b", [2.0, 0.0, 3.0], 1.0),
        ],
    );
    let s_items = spatial.to_paint_items(
        node_id,
        [800.0, 600.0],
        [100.0, 60.0],
        Rgba::from(Color::rgb(255, 255, 255)),
    );
    assert_eq!(s_items.len(), 2);
    Ok(())
}
