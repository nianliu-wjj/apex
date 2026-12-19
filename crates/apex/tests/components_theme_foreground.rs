//! Semantic foregrounds are independently overridable and reach retained widget paint.

use anyhow::Context as _;
use apex::components::widgets::{
    BaseState, PanelModel, Variant, WidgetSize, alert, button_view, card, dialog_view, panel_view,
    popover_view,
};
use apex::components::{
    ColorToken, ConfigOverrides, Element, OverlayKind, OverlayRequest, OverlayRoot, Theme,
    ThemeDocument, TokenSet, Ui, UiConfig,
};
use apex::core::{Color, PhysicalSize, Point, Rect};
use apex::scene::{Fill, Primitive, Scene};
use apex::text::TextSystem;

#[test]
fn card_foreground_is_paired_with_layer_and_repaints_its_title() -> anyhow::Result<()> {
    let (mut scene, mut ui) = text_fixture()?;
    let config = UiConfig::default();
    ui.set_view(
        &mut scene,
        Element::row([
            card(
                "fill",
                Element::text("illi"),
                Some(
                    Element::text("fill")
                        .key("footer")
                        .foreground_token(ColorToken::Info),
                ),
                &config,
            )
            .key("card")
            .width(200.0),
            panel_view("fill", Element::text("illi"), PanelModel::Static, &config)
                .key("panel")
                .width(200.0),
        ]),
    )?;
    for (doc, required) in documents() {
        for theme in check_pair(
            doc,
            "card-foreground",
            ColorToken::CardForeground,
            &[ColorToken::Layer],
            required,
        )? {
            ui.set_theme(theme);
            ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
            for (key, fill, ink) in [
                ("card", ColorToken::Layer, ColorToken::CardForeground),
                ("panel", ColorToken::Surface, ColorToken::Text),
            ] {
                let id = ui.find_by_key(key).context("widget key")?;
                assert_fill(
                    &scene,
                    ui.bounds(id).context("widget bounds")?,
                    theme.color(fill),
                );
                let title = *ui
                    .children(id)
                    .and_then(|children| children.first())
                    .context("title")?;
                assert_ink(
                    &scene,
                    ui.bounds(title).context("title bounds")?,
                    theme.color(ink),
                )?;
            }
            let footer = ui
                .find_by_key("footer")
                .and_then(|id| ui.bounds(id))
                .context("footer bounds")?;
            assert_ink(&scene, footer, theme.color(ColorToken::Info))?;
        }
    }
    Ok(())
}

#[test]
fn popover_foreground_tracks_overlay_without_restyling_dialog() -> anyhow::Result<()> {
    let (mut scene, mut ui) = text_fixture()?;
    let viewport = Rect::from_xywh(0.0, 0.0, 600.0, 200.0).context("viewport")?;
    let mut overlays = OverlayRoot::default();
    let popover = overlays.push(
        OverlayRequest::new(OverlayKind::Popover, "fill", (220.0, 112.0)),
        viewport,
    );
    let dialog = overlays.push(
        OverlayRequest::new(OverlayKind::Dialog, "fill", (220.0, 112.0)),
        viewport,
    );
    ui.set_view(
        &mut scene,
        Element::row([
            popover_view(
                overlays.get(popover).context("popover entry")?,
                Element::text("illi")
                    .key("body")
                    .foreground_token(ColorToken::Info),
                || {},
            )
            .key("popover"),
            dialog_view(
                overlays.get(dialog).context("dialog entry")?,
                Element::text("illi"),
                || {},
            )
            .key("dialog"),
        ]),
    )?;
    for (doc, required) in documents() {
        for theme in check_pair(
            doc,
            "popover-foreground",
            ColorToken::PopoverForeground,
            &[ColorToken::Overlay],
            required,
        )? {
            ui.set_theme(theme);
            ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
            for (key, fill, ink) in [
                (
                    "popover",
                    ColorToken::Overlay,
                    ColorToken::PopoverForeground,
                ),
                ("dialog", ColorToken::Surface, ColorToken::Text),
            ] {
                let id = ui.find_by_key(key).context("overlay key")?;
                assert_fill(
                    &scene,
                    ui.bounds(id).context("overlay bounds")?,
                    theme.color(fill),
                );
                let header = *ui
                    .children(id)
                    .and_then(|children| children.first())
                    .context("overlay header")?;
                let title = *ui
                    .children(header)
                    .and_then(|children| children.first())
                    .context("overlay title")?;
                assert_ink(
                    &scene,
                    ui.bounds(title).context("title bounds")?,
                    theme.color(ink),
                )?;
            }
            let body = ui
                .find_by_key("body")
                .and_then(|id| ui.bounds(id))
                .context("popover body")?;
            assert_ink(&scene, body, theme.color(ColorToken::Info))?;
        }
    }
    Ok(())
}

#[test]
fn secondary_foreground_tracks_live_button_states_without_restyling_ghost() -> anyhow::Result<()> {
    use ColorToken::*;
    let (mut scene, mut ui) = text_fixture()?;
    let size = PhysicalSize::new(600, 200);
    for (doc, required) in documents() {
        for theme in check_pair(
            doc,
            "secondary-foreground",
            SecondaryForeground,
            &[Subtle, SubtleHover, SubtlePressed],
            required,
        )? {
            let config =
                UiConfig::merge(&UiConfig::new(), &ConfigOverrides::default().theme(theme));
            let base = BaseState::new();
            let buttons = [
                ("secondary", Variant::Secondary, base),
                ("ghost", Variant::Ghost, base),
                ("selected", Variant::Secondary, base.with_selected(true)),
                ("disabled", Variant::Secondary, base.with_disabled(true)),
                ("loading", Variant::Secondary, base.with_loading(true)),
            ];
            ui.pointer_style(None, None);
            ui.set_view(
                &mut scene,
                Element::row(buttons.map(|(key, variant, state)| {
                    button_view("fill", variant, WidgetSize::Md, state, &config, || {})
                        .key(key)
                        .width(80.0)
                })),
            )?;
            ui.sync(&mut scene, size, 1.0)?;
            let id = ui.find_by_key("secondary").context("secondary button")?;
            let bounds = ui.bounds(id).context("secondary button bounds")?;
            let [left, top, right, bottom] = bounds.edges().map(f64::from);
            let point = Point::new(f64::midpoint(left, right), f64::midpoint(top, bottom));
            for (position, target, fill) in [
                (None, None, Subtle),
                (Some(point), None, SubtleHover),
                (Some(point), Some(id), SubtlePressed),
                (None, Some(id), Subtle),
            ] {
                ui.pointer_style(position, target);
                ui.sync(&mut scene, size, 1.0)?;
                assert_fill(&scene, bounds, theme.color(fill));
                assert_ink(&scene, bounds, theme.color(SecondaryForeground))?;
            }
            for (key, fill, ink) in [
                ("ghost", Canvas, Text),
                ("selected", Selected, OnSelected),
                ("disabled", Disabled, OnDisabled),
                ("loading", Disabled, OnDisabled),
            ] {
                let bounds = ui
                    .find_by_key(key)
                    .and_then(|id| ui.bounds(id))
                    .context(key)?;
                assert_fill(&scene, bounds, theme.color(fill));
                assert_ink(&scene, bounds, theme.color(ink))?;
            }
        }
    }
    Ok(())
}

#[test]
fn destructive_foreground_follows_danger_fill_and_preserves_disabled_priority() -> anyhow::Result<()>
{
    use ColorToken::*;
    let (mut scene, mut ui) = text_fixture()?;
    for (doc, required) in documents() {
        for theme in check_pair(
            doc,
            "destructive-foreground",
            DestructiveForeground,
            &[Danger],
            required,
        )? {
            let config =
                UiConfig::merge(&UiConfig::new(), &ConfigOverrides::default().theme(theme));
            let base = BaseState::new();
            let invalid = base.with_invalid(true);
            let button = |key, variant, state| {
                button_view("fill", variant, WidgetSize::Md, state, &config, || {})
                    .key(key)
                    .width(70.0)
            };
            ui.set_view(
                &mut scene,
                Element::row([
                    button("destructive", Variant::Danger, base),
                    button("pressed", Variant::Danger, base.with_pressed(true)),
                    button("invalid", Variant::Primary, invalid),
                    button("disabled", Variant::Danger, invalid.with_disabled(true)),
                    button("primary", Variant::Primary, base),
                    alert("fill", "illi", Variant::Danger, &config).key("alert"),
                ]),
            )?;
            ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
            for (key, fill, ink) in [
                ("destructive", Danger, DestructiveForeground),
                ("pressed", Danger, DestructiveForeground),
                ("invalid", Danger, DestructiveForeground),
                ("disabled", Disabled, OnDisabled),
                ("primary", Action, OnAction),
                ("alert", Danger, DestructiveForeground),
            ] {
                let bounds = ui
                    .find_by_key(key)
                    .and_then(|id| ui.bounds(id))
                    .context(key)?;
                assert_fill(&scene, bounds, theme.color(fill));
                assert_ink(&scene, bounds, theme.color(ink)).with_context(|| key)?;
            }
        }
    }
    Ok(())
}

fn text_fixture() -> anyhow::Result<(Scene, Ui)> {
    let mut text = TextSystem::without_system_fonts();
    text.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut scene = Scene::default();
    let ui = Ui::new(&mut scene, text)?;
    Ok((scene, ui))
}

fn documents() -> [(ThemeDocument, f64); 3] {
    let seed = Color::rgb(0, 95, 184);
    [
        (ThemeDocument::derive_from_seed("light", seed, false), 4.5),
        (ThemeDocument::derive_from_seed("dark", seed, true), 4.5),
        (
            ThemeDocument::derive_high_contrast("high contrast", seed),
            7.0,
        ),
    ]
}

#[expect(
    clippy::print_stdout,
    reason = "report measured foreground contrast for parity"
)]
fn check_pair(
    mut doc: ThemeDocument,
    css_name: &str,
    fg: ColorToken,
    backgrounds: &[ColorToken],
    required: f64,
) -> anyhow::Result<[Theme; 2]> {
    let theme = doc.resolve_theme();
    let ratio = backgrounds
        .iter()
        .map(|&bg| theme.color(fg).contrast_ratio(theme.color(bg)))
        .fold(f64::INFINITY, f64::min);
    println!(
        "{css_name} {}: {ratio:.4}:1 (required {required}:1)",
        doc.name()
    );
    assert!(ratio >= required);
    assert!(
        !doc.validate_contrast()
            .iter()
            .any(|issue| issue.foreground() == fg)
    );
    let css = format!("--apex-color-{css_name}: #{:06x};", theme.color(fg).rgb32());
    assert!(doc.to_css_vars().contains(&css));
    assert!(TokenSet::default_light().to_css_vars(&theme).contains(&css));
    let mut overridden = theme;
    for &bg in backgrounds {
        doc.set_override(fg, theme.color(bg));
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == fg && issue.background() == bg && issue.required() == required
        }));
        overridden = restored.resolve_theme();
    }
    Ok([theme, overridden])
}

fn assert_fill(scene: &Scene, bounds: Rect, color: Color) {
    assert!(
        scene.paint_items().iter().any(|item| matches!(item.draw(),
            Primitive::Quad(q) if q.bounds() == bounds && q.fill() == &Fill::Solid(color.into())
        )),
        "no {color:?} fill at {bounds:?}"
    );
}

fn assert_ink(scene: &Scene, bounds: Rect, color: Color) -> anyhow::Result<()> {
    let items = scene.paint_items();
    let mut glyphs = items.iter().filter_map(|item| match item.draw() {
        Primitive::Image(glyph) if glyph.bounds().intersect(bounds).is_some() => Some(glyph.tint()),
        _ => None,
    });
    assert_eq!(
        glyphs.next().context("no glyph in tested widget bounds")?,
        color.into()
    );
    assert!(glyphs.all(|ink| ink == color.into()));
    Ok(())
}
