//! Token snapshots and contrast checks for the built-in palettes.

use std::fmt::Write as _;

use apex::components::widgets::{BaseState, ResolvedRecipe, Variant};
use apex::components::{
    ColorToken, ConfigOverrides, Theme, ThemeDocument, ThemePreset, TokenSet, UiConfig,
    meets_wcag_aa,
};
use apex::core::Color;

#[test]
fn built_in_theme_palettes_match_the_reviewed_token_snapshot() -> std::fmt::Result {
    let mut snapshot = String::from("Token LIGHT DARK\n");
    for token in ColorToken::ALL {
        writeln!(
            snapshot,
            "{token:?} #{:06x} #{:06x}",
            Theme::LIGHT.color(token).rgb32(),
            Theme::DARK.color(token).rgb32(),
        )?;
    }
    assert!(
        snapshot
            .lines()
            .eq(include_str!("theme-tokens.txt").lines()),
        "{snapshot}"
    );
    Ok(())
}

#[test]
fn normal_text_and_control_states_meet_aa_in_standard_presets() {
    use ColorToken::*;
    for preset in ThemePreset::ALL
        .into_iter()
        .filter(|&p| p != ThemePreset::Contrast)
    {
        let theme = preset.theme();
        for surface in [Canvas, Surface, Layer, Overlay] {
            for ink in [
                Text,
                TextSecondary,
                TextTertiary,
                Action,
                Success,
                Warning,
                Danger,
            ] {
                assert!(
                    meets_wcag_aa(theme.color(ink), theme.color(surface), false),
                    "{ink:?} on {surface:?} in {theme:?}"
                );
            }
        }
        let config = UiConfig::merge(
            &UiConfig::new(),
            &ConfigOverrides::new().theme_preset(preset),
        );
        for variant in [
            Variant::Primary,
            Variant::Secondary,
            Variant::Ghost,
            Variant::Success,
            Variant::Warning,
            Variant::Danger,
        ] {
            let rest = BaseState::new();
            for state in [
                rest,
                rest.with_hovered(true),
                rest.with_pressed(true),
                rest.with_selected(true),
                rest.with_focused(true),
                rest.with_disabled(true),
                rest.with_loading(true),
                rest.with_invalid(true),
            ] {
                let recipe = ResolvedRecipe::resolve(&config, variant, state);
                assert!(
                    meets_wcag_aa(
                        *recipe.foreground().color(),
                        *recipe.background().color(),
                        false
                    ),
                    "{variant:?} {state:?} in {theme:?}"
                );
            }
        }
    }
}

#[test]
fn chart_1_meets_contrast_on_plot_surfaces_in_all_three_modes() -> Result<(), String> {
    check_chart_token(
        ColorToken::Chart1,
        "chart-1",
        [0x00674c, 0x87e1ac, 0x80ffbd],
    )
}

#[test]
fn chart_2_meets_contrast_on_plot_surfaces_in_all_three_modes() -> Result<(), String> {
    check_chart_token(
        ColorToken::Chart2,
        "chart-2",
        [0x315abc, 0x98b6ff, 0xa8c5ff],
    )
}

#[test]
fn chart_3_meets_contrast_on_plot_surfaces_in_all_three_modes() -> Result<(), String> {
    check_chart_token(
        ColorToken::Chart3,
        "chart-3",
        [0x6333a1, 0xd1a4e8, 0xe0b8ff],
    )
}

#[test]
fn chart_4_meets_contrast_on_plot_surfaces_in_all_three_modes() -> Result<(), String> {
    check_chart_token(
        ColorToken::Chart4,
        "chart-4",
        [0x9a4900, 0xf5b879, 0xffd18d],
    )
}

#[test]
fn chart_5_meets_contrast_on_plot_surfaces_in_all_three_modes() -> Result<(), String> {
    check_chart_token(
        ColorToken::Chart5,
        "chart-5",
        [0x9d2c53, 0xff9eb9, 0xffbbd2],
    )
}

#[expect(
    clippy::print_stdout,
    reason = "record measured contrast ratios with --nocapture"
)]
fn check_chart_token(token: ColorToken, css_name: &str, palette: [u32; 3]) -> Result<(), String> {
    use ColorToken::*;
    for ((mode, theme, minimum, dark, contrast), palette_code) in [
        ("light", Theme::LIGHT, 4.5, false, false),
        ("dark", Theme::DARK, 4.5, true, false),
        ("high-contrast", Theme::CONTRAST, 7.0, true, true),
    ]
    .into_iter()
    .zip(palette)
    {
        let ink = theme.color(token);
        assert_eq!(ink.rgb32(), palette_code);
        let min = [Canvas, Surface, Layer, Overlay]
            .into_iter()
            .map(|surface| ink.contrast_ratio(theme.color(surface)))
            .fold(f64::INFINITY, f64::min);
        println!("{css_name} {mode}: min contrast {min:.4}:1 (required {minimum}:1)");
        assert!(min >= minimum, "{css_name} {mode}: {min}");

        let mut doc = if contrast {
            ThemeDocument::derive_high_contrast(mode, Color::rgb(0, 95, 184))
        } else {
            ThemeDocument::derive_from_seed(mode, Color::rgb(0, 95, 184), dark)
        };
        let css = format!("--apex-color-{css_name}: #{palette_code:06x};");
        assert!(doc.to_css_vars().contains(&css));
        assert!(TokenSet::default_light().to_css_vars(&theme).contains(&css));
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token)
        );
        doc.set_override(token, theme.color(Canvas));
        let restored = ThemeDocument::from_json(&doc.to_json())?;
        assert_eq!(restored.resolve_theme().color(token), theme.color(Canvas));
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == token
                && issue.background() == Canvas
                && issue.required() == minimum
        }));
    }
    Ok(())
}
