//! Palette scope, pointer-state precedence, and paint/layout invalidation.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context;
use apex::runtime::{
    Color, ColorToken, HeadlessWindow, PhysicalSize, Point, Reactive, Theme, ViewHost, style, view,
};

#[test]
fn themed_surfaces_change_pixels_without_layout_or_build() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let disabled = graph.signal(false);
    let width = graph.signal(68.0_f32);
    let builds = Rc::new(Cell::new(0));
    let nested = Theme::LIGHT.with(ColorToken::Surface, Color::rgb(70, 39, 135));
    let mut host = ViewHost::new(graph, {
        let (disabled, width, builds) = (disabled.clone(), width.clone(), Rc::clone(&builds));
        move || {
            builds.set(builds.get() + 1);
            view! {
                Column(gap: 4, styled: style! { background_token: ColorToken::Canvas; }) {
                    Button(key: "save", width: width.get(), height: 30, disabled: disabled.get(), on_click: || {}) { "Save" }
                    Column(theme: nested, width: 68, height: 20, background_token: ColorToken::Surface) {}
                }
            }
        }
    });
    let size = PhysicalSize::new(100, 85);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.0))
    };
    let sample = |window: &HeadlessWindow, x: usize, y: usize| {
        window.pixels().get(y * *size.width() as usize + x).copied()
    };
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("mounted UI")?;
    let point = Point::new(62.0, 14.0);
    let button = ui.hit_test(point).context("button hit")?;
    let layouts = *ui.stats().layouts();
    assert_eq!(
        sample(&window, 62, 14),
        Some(Theme::LIGHT.color(ColorToken::Action).rgb32())
    );
    assert_eq!(
        sample(&window, 62, 39),
        Some(nested.color(ColorToken::Surface).rgb32())
    );
    ui.set_theme(Theme::DARK);
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("dark UI")?;
    assert_eq!(*ui.stats().layouts(), layouts);
    assert_eq!(builds.get(), 1);
    assert_eq!(ui.hit_test(point), Some(button));
    assert_eq!(
        sample(&window, 62, 14),
        Some(Theme::DARK.color(ColorToken::Action).rgb32())
    );
    assert_eq!(
        sample(&window, 62, 39),
        Some(nested.color(ColorToken::Surface).rgb32())
    );
    assert!(ui.pointer_style(Some(point), None));
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    assert_eq!(
        sample(&window, 62, 14),
        Some(Theme::DARK.color(ColorToken::Hover).rgb32())
    );
    let ui = host.ui_mut().context("hovered UI")?;
    assert!(ui.pointer_style(Some(point), Some(button)));
    assert!(ui.focus(Some(button)));
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    assert_eq!(
        sample(&window, 62, 14),
        Some(Theme::DARK.color(ColorToken::Pressed).rgb32())
    );
    assert_eq!(
        sample(&window, 50, 28),
        Some(Theme::DARK.color(ColorToken::Focus).rgb32())
    );
    assert_eq!(
        sample(&window, 50, 27),
        Some(Theme::DARK.color(ColorToken::FocusInner).rgb32())
    );
    disabled.set(true);
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    assert_eq!(
        sample(&window, 62, 14),
        Some(Theme::DARK.color(ColorToken::Disabled).rgb32())
    );
    let ui = host.ui_mut().context("disabled UI")?;
    assert_eq!(ui.focused(), None);
    assert!(!ui.activate(button));
    assert_eq!(*ui.stats().layouts(), layouts);
    assert!(!ui.pointer_style(Some(point), Some(button)));
    ui.set_theme(Theme::DARK);
    sync(&mut host, &mut window)?;
    assert!(!window.render()?);
    width.set(92.0);
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui().context("resized button")?;
    assert_eq!(ui.bounds(button).map(|rect| rect.size()[0]), Some(92.0));
    assert_eq!(*ui.stats().layouts(), layouts + 1);
    assert_eq!(builds.get(), 3);
    Ok(())
}

#[test]
fn palette_text_pairs_meet_aa_in_both_modes() {
    use apex::components::meets_wcag_aa;

    for (index, token) in ColorToken::ALL.into_iter().enumerate() {
        assert_eq!(token as usize, index);
    }
    for theme in [Theme::LIGHT, Theme::DARK] {
        for background in [
            ColorToken::Canvas,
            ColorToken::Surface,
            ColorToken::Layer,
            ColorToken::Overlay,
        ] {
            for text in [
                ColorToken::Text,
                ColorToken::TextSecondary,
                ColorToken::TextTertiary,
                ColorToken::Danger,
                ColorToken::Warning,
                ColorToken::Success,
                ColorToken::Info,
            ] {
                assert!(
                    meets_wcag_aa(theme.color(text), theme.color(background), false),
                    "{text:?} on {background:?} for {theme:?}"
                );
            }
        }
        for (text, background) in [
            (ColorToken::OnAction, ColorToken::Action),
            (ColorToken::OnAction, ColorToken::Hover),
            (ColorToken::OnAction, ColorToken::Pressed),
            (ColorToken::OnSelected, ColorToken::Selected),
            (ColorToken::OnDisabled, ColorToken::Disabled),
        ] {
            assert!(meets_wcag_aa(
                theme.color(text),
                theme.color(background),
                false
            ));
        }
    }
}

#[test]
fn material_fallback_repaints_nested_surfaces_without_relayout() -> anyhow::Result<()> {
    use apex::runtime::{Element, Material, MaterialBackend, MaterialFidelity, SystemPreferences};
    let painted = Material::Acrylic.resolve(false);
    assert_eq!(*painted.requested(), Material::Acrylic);
    assert_eq!(*painted.effective(), Material::Acrylic);
    assert_eq!(*painted.backend(), MaterialBackend::Scene);
    assert_eq!(*painted.fidelity(), MaterialFidelity::PaintedMaterial);
    assert_eq!(
        *Material::Acrylic.resolve(true).effective(),
        Material::Solid
    );
    let size = PhysicalSize::new(40, 40);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let mut host = ViewHost::new(Reactive::default(), || {
        Element::column([])
            .theme(Theme::DARK)
            .height(40.0)
            .width(40.0)
            .material(Material::Acrylic)
    });
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    let sample = 20 * 40 + 20;
    assert_ne!(
        window.pixels()[sample],
        Theme::DARK.color(ColorToken::Surface).rgb32()
    );
    let ui = host.ui_mut().context("mounted")?;
    let layouts = *ui.stats().layouts();
    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, false, true)));
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    assert_eq!(
        window.pixels()[sample],
        Theme::DARK.color(ColorToken::Surface).rgb32()
    );
    assert_eq!(*host.ui().context("mounted")?.stats().layouts(), layouts);
    Ok(())
}
