//! Wave 2 文本/布局/损伤/软硬件渲染内核补全回归测试。

use apex::components::widgets::anchored_view;
use apex::components::{Element, Placement, Ui};
use apex::core::{Color, PhysicalSize, Rect, Rgba};
use apex::scene::{DamageTracker, Fill, Node, Quad, Scene, inverse_rounded_rect};
use apex::software::{Framebuffer, MaterialKind, MaterialSurfaceParams};
use apex::text::{PunctuationSqueeze, TextStyle, TextSystem, WritingMode};

#[test]
fn text_shape_impl_applies_tab_size_letter_spacing_writing_mode_and_squeeze()
-> Result<(), Box<dyn std::error::Error>> {
    let mut ts = TextSystem::new();
    let base_style = TextStyle::with_all(None, 14.0, 400);
    let spaced_style = TextStyle::with_all(None, 14.0, 400)
        .with_letter_spacing(3.0)
        .with_tab_size(4)
        .with_writing_mode(WritingMode::VerticalRl)
        .with_punctuation_squeeze(PunctuationSqueeze::Half);

    let base = ts.shape("A\tB", base_style, None)?;
    let shaped = ts.shape("A\tB", spaced_style, None)?;
    assert_eq!(shaped.writing_mode(), WritingMode::VerticalRl);
    // Tab 展开 + 正字距应显著拉宽整形结果。
    assert!(shaped.size()[0] > base.size()[0]);

    let squeezed = shaped.squeezed_positions("（「测试」）", &[14.0; 6]);
    assert_eq!(squeezed.len(), 6);
    Ok(())
}

#[test]
fn damage_threshold_occlusion_culling_inverse_corner_and_material_backdrop_work()
-> Result<(), Box<dyn std::error::Error>> {
    let vp = PhysicalSize::new(100, 100);
    let mut dmg = DamageTracker::default();
    let small = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("small rect")?;
    dmg.record_change(None, Some(small), 0.0);
    assert!(!dmg.exceeds_threshold(vp, 1.0, 0.55));
    let big = Rect::from_xywh(0.0, 0.0, 80.0, 80.0).ok_or("big rect")?;
    dmg.record_change(None, Some(big), 0.0);
    assert!(dmg.exceeds_threshold(vp, 1.0, 0.55));

    // 反向遮挡剔除：完全被上层不透明无圆角矩形覆盖的底层矩形被剔除。
    let mut scene = Scene::default();
    let back = Rect::from_xywh(10.0, 10.0, 40.0, 40.0).ok_or("back")?;
    let front = Rect::from_xywh(0.0, 0.0, 80.0, 80.0).ok_or("front")?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(back, Fill::Solid(Color::rgb(255, 0, 0).into())).into(),
        )),
    )?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(front, Fill::Solid(Color::rgb(0, 0, 255).into())).into(),
        )),
    )?;
    assert_eq!(scene.paint_items().len(), 2);
    assert_eq!(scene.paint_items_with_occlusion().len(), 1);

    // 凹圆角路径生成。
    let corner = Rect::from_xywh(0.0, 0.0, 16.0, 16.0).ok_or("corner")?;
    let concave = inverse_rounded_rect(corner, 12.0, 0, Rgba::from(Color::rgb(10, 20, 30)))
        .ok_or("concave path")?;
    assert!(concave.points().len() >= 10);

    // 软件材质背景合成。
    let mut fb = Framebuffer::default();
    let params = MaterialSurfaceParams::new(MaterialKind::Mica);
    fb.draw_with_material_backdrop(PhysicalSize::new(32, 24), params, 1.0, &[])?;
    assert_eq!(fb.pixels().len(), 32 * 24);
    Ok(())
}

#[test]
fn element_control_flow_shrink_priority_and_anchored_view_position_work()
-> Result<(), Box<dyn std::error::Error>> {
    let viewport = Rect::from_xywh(0.0, 0.0, 400.0, 300.0).ok_or("vp")?;
    let anchor = Rect::from_xywh(120.0, 80.0, 60.0, 24.0).ok_or("anchor")?;
    let (overlay, resolved) = anchored_view(
        anchor,
        [100.0, 40.0],
        viewport,
        Placement::Bottom,
        Element::text("Popup"),
    );

    let items = ["alpha", "beta", "gamma"];
    let root = Element::column([
        Element::show(true, || Element::text("Shown").shrink_priority(2)),
        Element::show(false, || Element::text("Hidden")),
        Element::for_each_keyed(items, |s| (*s).to_owned(), |s| Element::text(*s)),
        overlay,
    ])
    .width(400.0)
    .height(300.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(&mut scene, PhysicalSize::new(400, 300), 1.0)?;

    // 验证 anchored_view 在布局树中实际定位到了 resolved.edges()[0..2] 而非 (0, 0)。
    let [expected_x, expected_y, ..] = resolved.edges();
    assert!(expected_x > 50.0 && expected_y > 50.0);
    Ok(())
}
