//! P1 end-to-end tests proving `Element::elevation`, `shadow`, `inset_shadow`, `ring_token`,
//! `opacity`, `blend_mode`, and `backdrop_blur` emit real `Primitive::Shadow` and `LayerSpec`
//! into the retained `Scene` through `Ui::sync`.

use apex::components::{BoxShadow, ColorToken, Element, ShadowSpec, Ui};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::scene::{BlendMode, Primitive, Scene};
use apex::text::TextSystem;

#[test]
fn element_elevation_shadow_ring_and_layer_spec_wire_end_to_end_into_scene()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;

    let view = Element::column([
        Element::column([Element::text("Elevated Card")])
            .background_token(ColorToken::Surface)
            .radius(8.0)
            .elevation(3)
            .ring_token(ColorToken::Stroke, 1.0)
            .width(200.0)
            .height(60.0),
        Element::column([Element::text("Inset Frosted")])
            .background_token(ColorToken::Layer)
            .radius(6.0)
            .inset_shadow(ShadowSpec::new(
                [0.0, 2.0],
                8.0,
                1.0,
                Rgba::new(Color::rgb(0, 0, 0), 90),
            ))
            .opacity(0.85)
            .blend_mode(BlendMode::Multiply)
            .backdrop_blur(12.0)
            .width(200.0)
            .height(60.0),
    ])
    .gap(12.0)
    .padding(16.0);

    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(320, 240), 1.0)?;

    let items = scene.paint_items();
    let outer_shadows = items
        .iter()
        .filter(|it| matches!(it.draw(), Primitive::Shadow(s) if !s.is_inset()))
        .count();
    let inset_shadows = items
        .iter()
        .filter(|it| matches!(it.draw(), Primitive::Shadow(s) if s.is_inset()))
        .count();
    let layered = items
        .iter()
        .filter(|it| {
            it.layer_spec().is_some_and(|spec| {
                spec.blend() == BlendMode::Multiply && spec.backdrop_blur() >= 12.0
            })
        })
        .count();

    assert!(
        outer_shadows >= 1,
        "expected outer ShadowQuad from .elevation(3)"
    );
    assert!(
        inset_shadows >= 1,
        "expected inset ShadowQuad from .inset_shadow(...)"
    );
    assert!(
        layered >= 1,
        "expected LayerSpec from .opacity().blend_mode().backdrop_blur()"
    );
    Ok(())
}

#[test]
fn shadow_stack_and_crisp_label_shadow_keep_local_painter_order()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let colors = [
        Color::rgb(20, 30, 40),
        Color::rgb(50, 60, 70),
        Color::rgb(80, 90, 100),
        Color::rgb(110, 120, 130),
    ]
    .map(Rgba::from);
    let [outer_front, inner_front, outer_back, inner_back] =
        colors.map(|color| ShadowSpec::new([0.0, 0.0], 2.0, 1.0, color));
    let text_shadow = Color::rgb(0, 0, 0).into();
    let text_ink = Color::rgb(255, 255, 255).into();
    let button = Element::browser_button("H", || {})
        .width(60.0)
        .height(24.0)
        .radius(7.0)
        .background(Color::rgb(120, 0, 0).into())
        .foreground(text_ink)
        .classes("ring-3 ring-[#5b5958]")
        .box_shadows([
            BoxShadow::Outset(outer_front),
            BoxShadow::Inset(inner_front),
            BoxShadow::Outset(outer_back),
            BoxShadow::Inset(inner_back),
        ])
        .text_shadow([2.0, 1.0], text_shadow);
    let view = Element::column([button]).padding(20.0).background(text_ink);
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(160, 100), 1.0)?;

    let items = scene.paint_items();
    let [
        Primitive::Quad(_),
        Primitive::Shadow(out_back),
        Primitive::Shadow(out_front),
        Primitive::Quad(fill),
        Primitive::Shadow(in_back),
        Primitive::Shadow(in_front),
        Primitive::Quad(ring),
        Primitive::Image(shadow),
        Primitive::Image(label),
    ] = items
        .iter()
        .map(|item| item.draw())
        .collect::<Vec<_>>()
        .as_slice()
    else {
        return Err(format!("unexpected painter order: {items:?}").into());
    };
    for (quad, spec, inset) in [
        (out_back, outer_back, false),
        (out_front, outer_front, false),
        (in_back, inner_back, true),
        (in_front, inner_front, true),
    ] {
        assert_eq!(quad.is_inset(), inset);
        assert_eq!(quad.color(), spec.color());
        assert_eq!(quad.radius(), if inset { 4.0 } else { 7.0 });
        assert_eq!(
            quad.rect().edges(),
            if inset {
                [23.0, 23.0, 77.0, 41.0]
            } else {
                [20.0, 20.0, 80.0, 44.0]
            }
        );
    }
    assert_eq!(fill.stroke(), 0.0);
    assert_eq!(ring.stroke(), 3.0);
    assert_eq!(shadow.tint(), text_shadow);
    assert_eq!(label.tint(), text_ink);
    assert_eq!(shadow.source(), label.source());
    let [l, t, r, b] = label.bounds().edges();
    assert_eq!(
        shadow.bounds().edges(),
        [l + 2.0, t + 1.0, r + 2.0, b + 1.0]
    );
    Ok(())
}
