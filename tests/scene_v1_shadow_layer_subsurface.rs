//! V1 tests for ShadowQuad primitive + 3-sigma damage expansion, RenderGraph/LayerSpec
//! offscreen capping & fallback, and SubsurfaceHost hole/z-order/input routing.

extern crate apex as apex_base;
use apex_base::core::{Color, Point, Rect, Rgba};
use apex_base::scene::{
    BlendMode, LayerSpec, Primitive, RenderGraph, Scene, ShadowQuad, Subsurface, SubsurfaceHost,
    SubsurfaceInputPolicy, SubsurfaceKind,
};

#[test]
fn shadow_quad_expands_damage_by_three_sigma_and_batches_cleanly()
-> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(40.0, 40.0, 120.0, 60.0).ok_or("rect")?;
    let shadow = ShadowQuad::new(rect, Rgba::new(Color::rgb(0, 0, 0), 64))
        .with_radius(8.0)
        .with_blur(10.0)
        .with_spread(2.0)
        .with_offset([0.0, 4.0]);

    let expanded = shadow.expanded_bounds();
    let [el, et, er, eb] = expanded.edges();
    // 3σ = 30px + spread 2px => 左右各外扩至少 32px。
    assert!(el <= 8.0 && er >= 192.0);
    assert!(et <= 12.0 && eb >= 136.0);

    let mut scene = Scene::default();
    let id = scene.insert_shadow(None, shadow)?;
    assert!(matches!(
        scene.get(id).and_then(|n| n.draw().as_ref()),
        Some(Primitive::Shadow(_))
    ));
    assert!(!scene.damage().rects().is_empty());

    let items = scene.paint_items();
    let batches = Scene::plan_batches(&items);
    assert_eq!(batches.len(), 1);
    Ok(())
}

#[test]
fn render_graph_caps_offscreen_layers_at_8_and_blur_radius_at_32() {
    let mut graph = RenderGraph::new();
    for i in 0..10 {
        let spec = LayerSpec::new()
            .with_opacity(0.9)
            .with_blend(BlendMode::Multiply)
            .with_backdrop_blur(48.0);
        graph.push_layer(i as u64, spec);
    }
    // 超过单帧 8 离屏层硬上限时，多余 2 层自动降级为 painted material 而不崩溃。
    assert_eq!(graph.active_offscreen_layers(), 8);
    assert_eq!(graph.degraded_layer_count(), 2);
    // 模糊半径自动钳制到 <= 32.0。
    assert!(graph.max_blur_radius_seen() <= 32.0);
}

#[test]
fn subsurface_host_routes_input_by_z_order_and_emits_scene_holes()
-> Result<(), Box<dyn std::error::Error>> {
    let mut host = SubsurfaceHost::new();
    let web_rect = Rect::from_xywh(20.0, 20.0, 400.0, 300.0).ok_or("web")?;
    let video_rect = Rect::from_xywh(100.0, 80.0, 200.0, 150.0).ok_or("video")?;
    let id_web = host.mount(Subsurface::new(
        1,
        web_rect,
        web_rect,
        SubsurfaceKind::WebView,
        SubsurfaceInputPolicy::NativeFirst,
    ));
    let id_vid = host.mount(Subsurface::new(
        2,
        video_rect,
        video_rect,
        SubsurfaceKind::Video,
        SubsurfaceInputPolicy::HostFirst,
    ));
    assert_eq!(host.hole_rects().len(), 2);
    // 重叠点优先命中 z-order 更高的 video 子表面。
    assert_eq!(host.hit_test(Point::new(150.0, 120.0)), Some(id_vid));
    assert_eq!(host.hit_test(Point::new(30.0, 30.0)), Some(id_web));
    assert_eq!(host.hit_test(Point::new(5.0, 5.0)), None);
    Ok(())
}
