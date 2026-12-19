//! Retained node identity, layout invalidation and scene projection tests.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use anyhow::Context;

use apex::components::{
    Element, FocusRingSpec, PointerInput, Role, TextDecoration, TextLineHeight, Ui, UiError,
};
use apex::core::{Color, PhysicalSize, Point};
use apex::layout::style_helpers::length;
use apex::layout::{Size, Style};
use apex::reactive::Reactive;
use apex::scene::{Fill, Node, Primitive, Scene};
use apex::text::{TextStyle, TextSystem};

const VIEWPORT: PhysicalSize = PhysicalSize::new(280, 120);

#[test]
fn keyed_reordering_preserves_nodes_actions_and_scoped_state() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let log = Rc::new(RefCell::new(Vec::new()));
    let make_row = |key: &'static str| {
        let activate = Rc::clone(&log);
        let mount = Rc::clone(&log);
        let graph = graph.clone();
        Element::button(key, move || activate.borrow_mut().push(("click", key)))
            .font_family("Cantarell")
            .key(key)
            .on_mount(move |owner| {
                mount.borrow_mut().push(("mount", key));
                let watch = Rc::clone(&mount);
                graph.effect(owner, move || watch.borrow_mut().push(("effect", key)));
                owner.on_cleanup(move || mount.borrow_mut().push(("unmount", key)));
            })
    };
    let mut scene = Scene::default();
    let unrelated = scene.insert(None, Node::default())?;
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    ui.set_view(
        &mut scene,
        Element::row([make_row("left"), make_row("right")]).gap(8.0),
    )?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let root = ui.view().ok_or_else(|| anyhow::anyhow!("no view"))?;
    let (left, right) = match ui.children(root) {
        Some(&[left, right]) => (left, right),
        _ => anyhow::bail!("expected two mounted siblings"),
    };
    let point = Point::new(9.0, 9.0);
    assert_eq!(ui.hit_test(point), Some(left));
    ui.set_view(
        &mut scene,
        Element::row([make_row("right"), make_row("left")]).gap(8.0),
    )?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(ui.children(root), Some([right, left].as_slice()));
    assert_eq!(ui.hit_test(point), Some(right));
    assert_eq!(ui.role(right), Some(Role::Button));
    assert_eq!(ui.label(left), Some("left"));
    assert!(ui.activate(right));
    ui.set_view(&mut scene, Element::row([make_row("left").disabled(true)]))?;
    assert!(!ui.activate(left));
    assert!(!ui.activate(right));
    assert_eq!(*graph.flush(16).ran(), 1);
    let bad = Element::row([make_row("left"), make_row("left")]);
    assert!(
        matches!(ui.set_view(&mut scene, bad), Err(UiError::DuplicateKey(key)) if key == "left")
    );
    assert_eq!(ui.children(root), Some([left].as_slice()));
    ui.unmount(&mut scene)?;
    assert!(scene.get(root).is_none());
    assert!(scene.get(unrelated).is_some());
    assert_eq!(
        &*log.borrow(),
        &[
            ("mount", "left"),
            ("mount", "right"),
            ("click", "right"),
            ("unmount", "right"),
            ("effect", "left"),
            ("unmount", "left")
        ]
    );
    Ok(())
}

#[test]
fn paint_only_does_not_reflow_and_equal_description_is_idle() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    let view = |width: f32, color: Color| {
        Element::row([Element::text("fill fill")
            .font_family("Cantarell")
            .foreground(color.into())
            .layout(Style {
                size: Size {
                    width: length(width),
                    ..Size::auto()
                },
                ..Style::default()
            })])
    };
    let blue = Color::rgb(20, 70, 180);
    let green = Color::rgb(20, 140, 50);
    ui.set_view(&mut scene, view(160.0, blue))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert!(
        scene
            .paint_items()
            .iter()
            .any(|item| matches!(item.draw(), Primitive::Image(_)))
    );
    let initial = ui.stats();
    let first_revision = scene.revision();
    ui.set_view(&mut scene, view(160.0, green))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(ui.stats().layouts(), initial.layouts());
    assert_eq!(*ui.stats().painted(), *initial.painted() + 1);
    assert_ne!(scene.revision(), first_revision);
    let recolored = ui.stats();
    let recolored_revision = scene.revision();
    ui.set_view(&mut scene, view(160.0, green))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(ui.stats().layouts(), recolored.layouts());
    assert_eq!(ui.stats().painted(), recolored.painted());
    assert_eq!(*ui.stats().last_paint_time(), std::time::Duration::ZERO);
    assert_eq!(scene.revision(), recolored_revision);
    ui.set_view(&mut scene, view(90.0, green))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(*ui.stats().layouts(), *initial.layouts() + 1);
    assert_eq!(*ui.stats().painted(), *recolored.painted() + 1);
    ui.sync(&mut scene, PhysicalSize::new(420, 180), 1.5)?;
    assert_eq!(*ui.stats().layouts(), *initial.layouts() + 1);
    assert_eq!(*ui.stats().painted(), *recolored.painted() + 2);
    Ok(())
}

#[test]
fn text_decoration_repaints_each_line_without_layout() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    let text = |decoration| {
        Element::text("Top\nBottom")
            .font_family("Cantarell")
            .text_decoration(decoration)
            .padding(8.0)
    };
    ui.set_view(&mut scene, text(TextDecoration::None))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let layout_count = *ui.stats().layouts();
    let quad_positions = |scene: &Scene| {
        scene
            .paint_items()
            .iter()
            .filter_map(|item| match item.draw() {
                Primitive::Quad(quad) => Some(quad.bounds().edges()[1]),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(quad_positions(&scene).is_empty());
    ui.set_view(&mut scene, text(TextDecoration::Underline))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let underlines = quad_positions(&scene);
    assert_eq!(underlines.len(), 2);
    assert!(underlines[0] > 8.0);
    ui.set_view(&mut scene, text(TextDecoration::LineThrough))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let strikethroughs = quad_positions(&scene);
    assert_eq!(strikethroughs.len(), 2);
    assert!(
        strikethroughs
            .iter()
            .zip(underlines)
            .all(|(strike, underline)| *strike < underline)
    );
    assert_eq!(*ui.stats().layouts(), layout_count);
    Ok(())
}

#[test]
fn browser_button_centers_its_label_within_asymmetric_padding() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut text = test_fonts()?;
    let [width, height] = text
        .shape(
            "fill",
            TextStyle::with_all(Some("Cantarell"), 16.0, 400),
            None,
        )?
        .size();
    let mut ui = Ui::new(&mut scene, text)?;
    let mut style = Style::default();
    style.padding.left = length(8.0);
    style.padding.right = length(16.0);
    style.padding.top = length(4.0);
    style.padding.bottom = length(8.0);
    let mut paint_label = |button: Element| -> anyhow::Result<[f32; 4]> {
        ui.set_view(
            &mut scene,
            button
                .layout(style.clone())
                .width(88.0)
                .height(44.0)
                .font_family("Cantarell")
                .font_size(16.0),
        )?;
        ui.sync(&mut scene, VIEWPORT, 1.0)?;
        scene
            .paint_items()
            .iter()
            .find_map(|item| match item.draw() {
                Primitive::Image(quad) => Some(quad.bounds().edges()),
                _ => None,
            })
            .ok_or_else(|| anyhow::anyhow!("missing label ink"))
    };
    let [x, y, ..] = paint_label(Element::button("fill", || {}))?;
    let [cx, cy, ..] = paint_label(Element::browser_button("fill", || {}))?;
    assert!((cx - x - (64.0 - width) * 0.5).abs() <= 1.0);
    assert!((cy - y - (32.0 - height) * 0.5).abs() <= 1.0);
    Ok(())
}

#[test]
fn browser_button_uses_rounded_intrinsic_normal_line_height() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    let mount = |ui: &mut Ui, scene: &mut Scene, button: Element| -> anyhow::Result<[f32; 2]> {
        ui.set_view(
            scene,
            Element::row([button
                .key("intrinsic")
                .padding(0.0)
                .font_family("Cantarell")
                .font_size(17.0)])
            .layout(Style {
                display: apex::layout::style::Display::Flex,
                align_items: apex::layout::style::AlignItems::START,
                ..Style::default()
            }),
        )?;
        ui.sync(scene, VIEWPORT, 1.0)?;
        let id = ui.find_by_key("intrinsic").context("intrinsic button")?;
        Ok(ui.visible_bounds(id).context("intrinsic bounds")?.size())
    };
    let browser = || Element::browser_button("ill", || {});
    assert_eq!(mount(&mut ui, &mut scene, browser())?, [14.0, 21.0]);
    assert_eq!(
        mount(
            &mut ui,
            &mut scene,
            browser().line_height(TextLineHeight::absolute(24.0))
        )?,
        [14.0, 24.0]
    );
    assert_eq!(mount(&mut ui, &mut scene, browser())?, [14.0, 21.0]);
    Ok(())
}

#[test]
fn browser_button_wraps_and_centers_each_line_at_its_explicit_line_height() -> anyhow::Result<()> {
    let mut fonts = test_fonts()?;
    let style = TextStyle::with_all(Some("Cantarell"), 16.0, 400);
    let [two_words, _] = fonts.shape("fill fill", style, None)?.size();
    let content_width = two_words.ceil() + 2.0;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts)?;
    let button = || {
        Element::browser_button("fill fill fill", || {})
            .key("wrapped")
            .font_family("Cantarell")
            .width(content_width + 16.0)
            .text_decoration(TextDecoration::Underline)
    };
    let sync = |ui: &mut Ui, scene: &mut Scene, view| -> anyhow::Result<f32> {
        ui.set_view(scene, Element::column([view]))?;
        ui.sync(scene, VIEWPORT, 1.0)?;
        let id = ui
            .find_by_key("wrapped")
            .ok_or_else(|| anyhow::anyhow!("missing button"))?;
        Ok(ui
            .visible_bounds(id)
            .ok_or_else(|| anyhow::anyhow!("missing button box"))?
            .size()[1])
    };
    // Tailwind's 24 px base leading must reach layout; the CSS adapter's 30 px replaces it.
    let utility_height = sync(&mut ui, &mut scene, button().classes("text-base"))?;
    assert!((utility_height - 64.0).abs() < 0.01, "{utility_height}");
    use apex::components::css::{MediaEnv, StyleNode, StyleSheet};
    let sheet = StyleSheet::parse("button { line-height: 30px; }")?;
    let computed = sheet.compute_style(
        &StyleNode::new("button"),
        &[],
        None,
        &MediaEnv::default(),
        None,
        0.0,
    );
    let explicit_height = sync(&mut ui, &mut scene, computed.apply_to(button()))?;
    assert!((explicit_height - 76.0).abs() < 0.01, "{explicit_height}");
    let lines: Vec<_> = scene
        .paint_items()
        .iter()
        .filter_map(|item| match item.draw() {
            Primitive::Quad(quad) if quad.bounds().size()[1] < 4.0 => Some(quad.bounds().edges()),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1][0] > lines[0][0]);
    assert!((lines[1][1] - lines[0][1] - 30.0).abs() < 0.01);
    for [l, _, r, _] in lines {
        assert!((l + r - content_width - 16.0).abs() < 0.01);
    }
    let layouts = *ui.stats().layouts();
    let _ = sync(
        &mut ui,
        &mut scene,
        button().line_height(TextLineHeight::absolute(30.0)),
    )?;
    assert_eq!(*ui.stats().layouts(), layouts);
    Ok(())
}

#[test]
fn press_travel_moves_hit_geometry_without_relayout_and_restores_on_disable() -> anyhow::Result<()>
{
    let activations = Rc::new(Cell::new(0));
    let view = |travel, disabled| {
        let activations = activations.clone();
        Element::row([
            Element::browser_button("A", move || activations.set(activations.get() + 1))
                .key("pressed")
                .font_family("Cantarell")
                .width(20.0)
                .height(20.0)
                .press_travel(travel)
                .disabled(disabled),
            Element::text("B").key("sibling").width(20.0).height(20.0),
        ])
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    ui.set_view(&mut scene, view([0.0, 4.0], false))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let button = ui
        .find_by_key("pressed")
        .ok_or_else(|| anyhow::anyhow!("button"))?;
    let sibling = ui
        .find_by_key("sibling")
        .ok_or_else(|| anyhow::anyhow!("sibling"))?;
    let sibling_bounds = ui.bounds(sibling);
    let layouts = *ui.stats().layouts();
    let bounds = |ui: &Ui| ui.bounds(button).map(|r| r.edges());
    assert!(ui.set_visual_translation(button, [2.0, 1.0]));
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 1.0, 22.0, 21.0]));
    let down = Some(Point::new(10.0, 2.0));
    let down_op = PointerInput::Down { extend: false };
    assert!(ui.pointer_input(down_op, down)?);
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 5.0, 22.0, 25.0]));
    assert_eq!(*ui.stats().last_geometry_nodes(), 1);
    assert_ne!(ui.hit_test(Point::new(10.0, 2.0)), Some(button));
    assert_eq!(ui.hit_test(Point::new(10.0, 24.0)), Some(button));
    ui.pointer_input(PointerInput::Move, None)?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 5.0, 22.0, 25.0]));
    ui.set_view(&mut scene, view([0.0, 6.0], false))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 7.0, 22.0, 27.0]));
    ui.pointer_input(PointerInput::Up, Some(Point::new(10.0, 26.0)))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 1.0, 22.0, 21.0]));
    assert_eq!(activations.get(), 1);

    assert!(ui.hold_browser_button_space(button));
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 7.0, 22.0, 27.0]));
    ui.set_view(&mut scene, view([0.0, 6.0], true))?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(bounds(&ui), Some([2.0, 1.0, 22.0, 21.0]));
    assert!(!ui.release_browser_button_space());
    assert_eq!(activations.get(), 1);
    assert_eq!(ui.bounds(sibling), sibling_bounds);
    assert_eq!(*ui.stats().layouts(), layouts);
    Ok(())
}

#[test]
fn mounted_button_weight_updates_intrinsic_width_and_ink() -> anyhow::Result<()> {
    use apex::components::css::{MediaEnv, StyleNode, StyleSheet};

    let mut fonts = test_fonts()?;
    let label = "fill fill";
    let regular = TextStyle::with_all(Some("Cantarell"), 16.0, 400);
    let width = fonts.shape(label, regular, None)?.size()[0];
    let heavier = fonts.shape(label, regular.with_weight(600), None)?.size()[0];
    assert!((heavier - width).abs() > 0.01);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts)?;
    let button = || {
        Element::browser_button(label, || {})
            .key("font")
            .font_family("Cantarell")
    };
    let mount = |ui: &mut Ui, scene: &mut Scene, element| -> anyhow::Result<_> {
        ui.set_view(scene, Element::row([element]))?;
        ui.sync(scene, VIEWPORT, 1.0)?;
        let id = ui
            .find_by_key("font")
            .ok_or_else(|| anyhow::anyhow!("button"))?;
        let measured = ui
            .bounds(id)
            .ok_or_else(|| anyhow::anyhow!("layout"))?
            .size()[0];
        let ink: Vec<_> = scene
            .paint_items()
            .iter()
            .filter_map(|item| match item.draw() {
                Primitive::Image(image) => Some(image.bitmap().bytes().to_vec()),
                _ => None,
            })
            .collect();
        assert!(!ink.is_empty());
        Ok((id, measured, ink))
    };
    let (id, normal, ink) = mount(&mut ui, &mut scene, button())?;
    let (same, semibold, heavier_ink) =
        mount(&mut ui, &mut scene, button().classes("font-semibold"))?;
    assert_eq!(same, id);
    assert!((semibold - normal - (heavier - width)).abs() <= 1.0);
    assert_ne!(ink, heavier_ink);
    let sheet = StyleSheet::parse("button { font-weight: 600; }")?;
    let computed = sheet.compute_style(
        &StyleNode::new("button"),
        &[],
        None,
        &MediaEnv::default(),
        None,
        0.0,
    );
    let layouts = *ui.stats().layouts();
    assert_eq!(
        mount(&mut ui, &mut scene, computed.apply_to(button()))?,
        (id, semibold, heavier_ink)
    );
    assert_eq!(*ui.stats().layouts(), layouts);
    assert_eq!(
        mount(&mut ui, &mut scene, button().font_weight(400))?,
        (id, normal, ink)
    );
    Ok(())
}

fn test_fonts() -> Result<TextSystem, apex::text::TextError> {
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    Ok(fonts)
}

#[test]
fn button_recipe_reacts_to_pointer_in_a_paint_only_update() -> anyhow::Result<()> {
    use apex::components::widgets::{BaseState, Variant, WidgetSize, button_view};
    use apex::components::{ColorToken, Theme, UiConfig};
    use apex::scene::Fill;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    ui.set_view(
        &mut scene,
        button_view(
            "Run",
            Variant::Secondary,
            WidgetSize::Md,
            BaseState::new(),
            &UiConfig::default(),
            || {},
        ),
    )?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let root = ui.view().ok_or_else(|| anyhow::anyhow!("no view"))?;
    let layout_count = *ui.stats().layouts();
    let point = Point::new(9.0, 9.0);
    for (position, capture, token) in [
        (None, None, ColorToken::Subtle),
        (Some(point), None, ColorToken::SubtleHover),
        (Some(point), Some(root), ColorToken::SubtlePressed),
        (None, Some(root), ColorToken::Subtle),
    ] {
        ui.pointer_style(position, capture);
        ui.sync(&mut scene, VIEWPORT, 1.0)?;
        let expected = Fill::Solid(Theme::LIGHT.color(token).into());
        assert!(
            scene.paint_items().iter().any(|item| {
                matches!(item.draw(), Primitive::Quad(quad) if quad.fill() == &expected)
            }),
            "missing {token:?} fill"
        );
        assert_eq!(*ui.stats().layouts(), layout_count);
    }
    Ok(())
}

#[test]
fn keyboard_focus_halo_paints_and_invalidates_outside_the_hit_box() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, test_fonts()?)?;
    let white = Color::rgb(255, 255, 255);
    let black = Color::rgb(16, 16, 16);
    let ring = FocusRingSpec::new(black, 2.0, 0.0, 4.0).with_halo(white, 1.0);
    assert!(ring.with_halo(white, f32::NAN).halo().is_none());
    ui.set_view(
        &mut scene,
        Element::column([Element::browser_button("Tab", || {})
            .key("test-focus")
            .font_family("Cantarell")
            .width(36.0)
            .height(24.0)
            .focus_ring(ring)])
        .padding(16.0),
    )?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    let button = ui.find_by_key("test-focus").context("button")?;
    let before = ui.stats();
    let bounds = ui.visible_bounds(button).context("initial bounds")?;
    let inside = Some(Point::new(30.5, 20.5));
    let halo_point = Point::new(30.5, 15.5);
    let strokes = |scene: &Scene| {
        scene
            .paint_items()
            .iter()
            .filter_map(|item| match item.draw() {
                Primitive::Quad(q) if q.stroke() > 0.0 => {
                    Some((q.bounds().edges(), q.fill().clone(), q.stroke(), q.radius()))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let damaged = |scene: &Scene| {
        scene.damage().is_full_redraw()
            || scene
                .damage()
                .rects()
                .iter()
                .any(|rect| rect.contains(halo_point))
    };
    ui.pointer_input(PointerInput::Down { extend: false }, inside)?;
    ui.pointer_input(PointerInput::Up, inside)?;
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(ui.focused(), Some(button));
    assert!(strokes(&scene).is_empty());

    scene.clear_damage();
    assert!(ui.reveal_focus());
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert_eq!(ui.stats().layouts(), before.layouts());
    assert_eq!(ui.visible_bounds(button), Some(bounds));
    assert_ne!(ui.hit_test(halo_point), Some(button));
    assert_eq!(
        strokes(&scene),
        [
            (
                [15.0, 15.0, 53.0, 41.0],
                Fill::Solid(white.into()),
                1.0,
                5.0
            ),
            (
                [16.0, 16.0, 52.0, 40.0],
                Fill::Solid(black.into()),
                2.0,
                4.0
            )
        ],
    );
    assert!(damaged(&scene));

    scene.clear_damage();
    assert!(ui.focus(None));
    ui.sync(&mut scene, VIEWPORT, 1.0)?;
    assert!(strokes(&scene).is_empty());
    assert!(damaged(&scene));
    Ok(())
}
