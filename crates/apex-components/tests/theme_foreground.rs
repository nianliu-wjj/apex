//! Semantic foregrounds are independently overridable and reach retained widget paint.

use anyhow::Context as _;
use apex_components::widgets::{PanelModel, card, dialog_view, panel_view, popover_view};
use apex_components::{
    ColorToken, Element, OverlayKind, OverlayRequest, OverlayRoot, Theme, ThemeDocument, TokenSet,
    Ui, UiConfig,
};
use apex_core::{Color, PhysicalSize, Rect};
use apex_scene::{Fill, Primitive, Scene};
use apex_text::TextSystem;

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
            ColorToken::Layer,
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
            ColorToken::Overlay,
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
    bg: ColorToken,
    required: f64,
) -> anyhow::Result<[Theme; 2]> {
    let theme = doc.resolve_theme();
    let ratio = theme.color(fg).contrast_ratio(theme.color(bg));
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
    doc.set_override(fg, theme.color(bg));
    let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
    assert!(restored.validate_contrast().iter().any(|issue| {
        issue.foreground() == fg && issue.background() == bg && issue.required() == required
    }));
    Ok([theme, restored.resolve_theme()])
}

fn assert_fill(scene: &Scene, bounds: Rect, color: Color) {
    assert!(
        scene.paint_items().iter().any(|item| matches!(item.draw(),
            Primitive::Quad(q) if q.bounds() == bounds && q.fill() == Fill::Solid(color.into())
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
        glyphs
            .next()
            .context("no glyph in tested title or footer")?,
        color.into()
    );
    assert!(glyphs.all(|ink| ink == color.into()));
    Ok(())
}
