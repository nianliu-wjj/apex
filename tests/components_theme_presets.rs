//! Profile configuration reaches retained widgets without recreating focused input.

use std::{cell::RefCell, rc::Rc};

use anyhow::Context as _;
use apex::components::widgets::{BaseState, Variant, WidgetSize, button_view};
use apex::components::{
    ColorToken, ConfigOverrides, Density, Element, TextCommand, Theme, ThemeDocument, ThemePreset,
    Ui, UiConfig,
};
use apex::core::{PhysicalSize, Rect};
use apex::scene::{Fill, Primitive, Scene};
use apex::text::TextSystem;

#[test]
fn element_plus_light_profile_resolves_accessible_tokens_and_metrics() {
    let theme = ThemePreset::ElementPlusLight.theme();
    assert_eq!(theme, Theme::ELEMENT_PLUS_LIGHT);
    for (token, rgb) in [
        (ColorToken::Canvas, 0xf5f7fa),
        (ColorToken::Layer, 0xffffff),
        (ColorToken::Text, 0x242424),
        (ColorToken::TextSecondary, 0x606266),
        (ColorToken::Action, 0x176bb4),
        (ColorToken::Hover, 0x145b9a),
        (ColorToken::Pressed, 0x104d84),
        (ColorToken::Divider, 0xdcdfe6),
    ] {
        assert_eq!(theme.color(token).rgb32(), rgb, "{token:?}");
    }
    assert_palette_contrast("Element Plus light", theme);

    let cfg = UiConfig::merge(
        &UiConfig::new(),
        &ConfigOverrides::new().theme_preset(ThemePreset::ElementPlusLight),
    );
    assert_eq!(cfg.tokens().font_size_md(), 14.0);
    assert_eq!(cfg.tokens().radius_md(), 4.0);
    assert_eq!(cfg.tokens().success(), theme.color(ColorToken::Success));
}

#[test]
fn naive_ui_light_profile_resolves_accessible_tokens_and_metrics() {
    let theme = ThemePreset::NaiveUiLight.theme();
    assert_eq!(theme, Theme::NAIVE_UI_LIGHT);
    for (token, rgb) in [
        (ColorToken::Canvas, 0xf8f8fa),
        (ColorToken::Layer, 0xffffff),
        (ColorToken::Text, 0x242424),
        (ColorToken::Action, 0x087a44),
        (ColorToken::Hover, 0x086b3c),
        (ColorToken::Pressed, 0x06572f),
        (ColorToken::Selected, 0xd5ece1),
        (ColorToken::OnSelected, 0x06572f),
    ] {
        assert_eq!(theme.color(token).rgb32(), rgb, "{token:?}");
    }
    assert_palette_contrast("Naive UI light", theme);
    let cfg = UiConfig::merge(
        &UiConfig::new(),
        &ConfigOverrides::new().theme_preset(ThemePreset::NaiveUiLight),
    );
    assert_eq!(cfg.tokens().font_size_lg(), 16.0);
    assert_eq!(cfg.tokens().radius_md(), 3.0);
    assert_eq!(cfg.tokens().danger(), theme.color(ColorToken::Danger));
}

#[test]
fn switching_presets_repaints_buttons_and_retains_focused_input() -> anyhow::Result<()> {
    let mut text = TextSystem::without_system_fonts();
    text.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, text)?;
    let size = PhysicalSize::new(400, 144);
    let value = Rc::new(RefCell::new(String::new()));
    let mut config = UiConfig::merge(
        &UiConfig::new(),
        &ConfigOverrides::new()
            .locale("de-DE")
            .density(Density::Compact),
    );
    let mut focused = None;
    for preset in [
        ThemePreset::Light,
        ThemePreset::Dark,
        ThemePreset::Contrast,
        ThemePreset::ElementPlusLight,
        ThemePreset::NaiveUiLight,
    ] {
        config = UiConfig::merge(&config, &ConfigOverrides::new().theme_preset(preset));
        assert_eq!(config.locale(), "de-DE");
        assert_eq!(config.density(), Density::Compact);
        ui.set_view(
            &mut scene,
            Element::column([
                Element::text_input("Input", value.borrow().as_str(), {
                    let value = Rc::clone(&value);
                    move |next| *value.borrow_mut() = next
                })
                .key("input"),
                button_view(
                    "fill",
                    Variant::Primary,
                    WidgetSize::Md,
                    BaseState::new(),
                    &config,
                    || {},
                )
                .key("button"),
            ])
            .background_token(ColorToken::Canvas)
            .theme(config.theme()),
        )?;
        ui.sync(&mut scene, size, 1.0)?;
        let field = ui.find_by_key("input").context("input")?;
        if let Some(original) = focused {
            assert_eq!(field, original);
        } else {
            assert!(ui.focus_next(false));
            assert!(ui.edit_text(TextCommand::Commit("fill")));
            assert!(ui.set_input_selection(field, 1, 3));
            focused = Some(field);
        }
        assert_eq!(ui.focused(), Some(field));
        assert_eq!(ui.input_value(field), Some("fill"));
        assert_eq!(ui.input_selection(field), Some((1, 3)));
        let button = bounds(&ui, "button")?;
        let theme = preset.theme();
        let paint = scene.paint_items();
        assert!(paint.iter().any(|item| matches!(item.draw(), Primitive::Quad(q)
            if q.bounds() == button && q.fill() == &Fill::Solid(theme.color(ColorToken::Action).into())
             && q.radius() == theme.metrics().radius_md()
        )), "{preset:?}: button did not use the profile's palette and radius");
        assert!(paint.iter().any(|item| matches!(item.draw(), Primitive::Image(glyph)
            if glyph.bounds().intersect(button).is_some() && glyph.tint() == theme.color(ColorToken::OnAction).into()
        )), "{preset:?}: button ink did not use the profile");
    }
    Ok(())
}

fn assert_palette_contrast(name: &str, theme: Theme) {
    let mut doc = ThemeDocument::derive_from_seed(name, theme.color(ColorToken::Action), false);
    for token in ColorToken::ALL {
        doc.set_override(token, theme.color(token));
    }
    let issues = doc.validate_contrast();
    assert!(issues.is_empty(), "{name}: {issues:?}");
}

fn bounds(ui: &Ui, key: &str) -> anyhow::Result<Rect> {
    ui.find_by_key(key)
        .and_then(|id| ui.bounds(id))
        .with_context(|| format!("{key} bounds"))
}
