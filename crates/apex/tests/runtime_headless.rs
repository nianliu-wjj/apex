//! Deterministic frame lifecycle without a native event loop.

use apex::runtime::{Color, HeadlessWindow, PhysicalSize};
use apex::software::FramebufferError;

#[test]
fn first_frame_resize_and_batching_do_not_create_idle_frames() -> Result<(), FramebufferError> {
    let size = PhysicalSize::new(2, 3);
    let blue = Color::rgb(0, 0, 255);
    let mut window = HeadlessWindow::new(size, blue);
    assert!(window.render()?);
    assert_eq!(window.pixels(), &[255; 6]);
    for _ in 0..10_000 {
        assert!(!window.render()?);
    }
    assert_eq!(window.stats().frames(), 1);
    assert_eq!(
        window.stats().last_frame_time(),
        window.stats().last_render_time()
    );
    window.set_background(Color::default());
    window.set_background(blue);
    window.resize(PhysicalSize::new(1, 2));
    assert!(window.render()?);
    assert_eq!(window.pixels(), &[255; 2]);
    window.resize(PhysicalSize::default());
    assert!(!window.render()?);
    assert!(window.pixels().is_empty());
    assert_eq!(window.stats().frames(), 2);
    assert_eq!(window.stats().gpu_submissions(), 0);
    Ok(())
}

#[test]
fn retained_scene_changes_are_visible_headlessly_and_idle_is_free()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::core::Rect;
    use apex::scene::{Fill, Node, Quad};

    let mut window = HeadlessWindow::new(PhysicalSize::new(3, 1), Color::default());
    let rect = Rect::from_xywh(1.0, 0.0, 1.0, 1.0).ok_or("test bounds")?;
    let red = Color::rgb(255, 0, 0);
    let node = window.scene_mut().insert(
        None,
        Node::default().with_draw(Some(Quad::new(rect, Fill::Solid(red.into())).into())),
    )?;
    assert!(window.render()?);
    assert_eq!(window.pixels(), [0, red.rgb32(), 0]);
    assert!(!window.render()?);
    window.scene_mut().remove(node)?;
    assert!(window.render()?);
    assert_eq!(window.pixels(), [0, 0, 0]);
    assert_eq!(window.stats().frames(), 2);
    Ok(())
}

#[test]
fn tiled_redraw_matches_a_full_composite_at_fractional_scale()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::core::{Rect, Rgba};
    use apex::scene::{Fill, Node, Quad};
    use apex::software::Framebuffer;

    let size = PhysicalSize::new(160, 96);
    let background = Color::rgb(42, 48, 54);
    let scale = 1.25;
    let mut window = HeadlessWindow::new(size, background);
    window.set_scale_factor(scale)?;
    let make_node = |x, width, layer, feather, color| {
        let rect = Rect::from_xywh(x, 16.0, width, 16.0).ok_or("test bounds")?;
        Ok::<_, Box<dyn std::error::Error>>(
            Node::default().with_layer(layer).with_draw(Some(
                Quad::new(rect, Fill::Solid(color))
                    .rounded(3.0)
                    .feathered(feather)
                    .into(),
            )),
        )
    };
    let moving = window.scene_mut().insert(
        None,
        make_node(12.0, 24.0, 0, 2.0, Rgba::new(Color::rgb(246, 62, 44), 200))?,
    )?;
    window.scene_mut().insert(
        None,
        make_node(0.0, 100.0, 1, 0.0, Rgba::new(Color::rgb(52, 120, 211), 152))?,
    )?;
    assert!(window.render()?);
    for x in [28.0, 64.0, 96.0] {
        let scene = window.scene_mut();
        scene.update(
            moving,
            make_node(x, 24.0, 0, 2.0, Rgba::new(Color::rgb(246, 62, 44), 200))?,
        )?;
        assert!(!scene.damage().is_full_redraw());
        assert!(!scene.damage().rects().is_empty());
        let mut reference = Framebuffer::default();
        reference.draw(size, background, scale, &scene.paint_items())?;
        assert!(window.render()?);
        assert_eq!(window.pixels(), reference.pixels());
        assert!(!window.render()?);
    }
    Ok(())
}

#[test]
fn fixed_labels_update_in_place_without_layout() -> Result<(), Box<dyn std::error::Error>> {
    use apex::runtime::{Element, Scene, Ui};
    use apex::text::TextSystem;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let size = PhysicalSize::new(240, 128);
    ui.set_view(&mut scene, Element::fixed_text("9", 48.0, 24.0))?;
    ui.sync(&mut scene, size, 1.25)?;
    let label = ui.view().ok_or("fixed label")?;
    let original = ui.bounds(label);
    let layout_passes = *ui.stats().layouts();
    let revision = scene.revision();
    assert!(ui.set_fixed_text(label, "a much longer label")?);
    assert!(!ui.set_fixed_text(label, "a much longer label")?);
    ui.sync(&mut scene, size, 1.25)?;
    assert_eq!(ui.label(label), Some("a much longer label"));
    assert_eq!(ui.bounds(label), original);
    assert_eq!(*ui.stats().layouts(), layout_passes);
    assert_ne!(scene.revision(), revision);
    ui.set_view(&mut scene, Element::text("intrinsic"))?;
    ui.sync(&mut scene, size, 1.25)?;
    assert_eq!(*ui.stats().layouts(), layout_passes + 1);
    Ok(())
}
