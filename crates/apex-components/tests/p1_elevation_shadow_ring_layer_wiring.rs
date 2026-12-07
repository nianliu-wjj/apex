//! P1 end-to-end tests proving `Element::elevation`, `shadow`, `inset_shadow`, `ring_token`,
//! `opacity`, `blend_mode`, and `backdrop_blur` emit real `Primitive::Shadow` and `LayerSpec`
//! into the retained `Scene` through `Ui::sync`.

use apex_components::{ColorToken, Element, ShadowSpec, Ui};
use apex_core::{Color, PhysicalSize, Rgba};
use apex_scene::{BlendMode, Primitive, Scene};
use apex_text::TextSystem;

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
