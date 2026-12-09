//! Golden snapshot for the built-in light and dark palettes.

use std::fmt::Write as _;

use apex_components::widgets::{BaseState, ResolvedRecipe, Variant};
use apex_components::{
    ColorToken, ConfigOverrides, Theme, ThemeDocument, TokenSet, UiConfig, meets_wcag_aa,
};
use apex_core::Color;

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
fn normal_text_and_control_states_meet_aa_in_both_themes() {
    use ColorToken::*;
    for theme in [Theme::LIGHT, Theme::DARK] {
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
        let config = UiConfig::merge(&UiConfig::new(), &ConfigOverrides::default().theme(theme));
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
#[expect(
    clippy::print_stdout,
    reason = "record measured contrast ratios with --nocapture"
)]
fn chart_1_meets_contrast_on_plot_surfaces_in_all_three_modes() -> Result<(), String> {
    use ColorToken::*;
    for (mode, theme, minimum, palette_code, dark, contrast) in [
        ("light", Theme::LIGHT, 4.5, 0x00674c, false, false),
        ("dark", Theme::DARK, 4.5, 0x87e1ac, true, false),
        ("high-contrast", Theme::CONTRAST, 7.0, 0x80ffbd, true, true),
    ] {
        let ink = theme.color(Chart1);
        assert_eq!(ink.rgb32(), palette_code);
        let min = [Canvas, Surface, Layer, Overlay]
            .into_iter()
            .map(|surface| ink.contrast_ratio(theme.color(surface)))
            .fold(f64::INFINITY, f64::min);
        println!("chart-1 {mode}: min contrast {min:.4}:1 (required {minimum}:1)");
        assert!(min >= minimum, "chart-1 {mode}: {min}");

        let mut doc = if contrast {
            ThemeDocument::derive_high_contrast(mode, Color::rgb(0, 95, 184))
        } else {
            ThemeDocument::derive_from_seed(mode, Color::rgb(0, 95, 184), dark)
        };
        let css = format!("--apex-color-chart-1: #{palette_code:06x};");
        assert!(doc.to_css_vars().contains(&css));
        assert!(TokenSet::default_light().to_css_vars(&theme).contains(&css));
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == Chart1)
        );
        doc.set_override(Chart1, theme.color(Canvas));
        let restored = ThemeDocument::from_json(&doc.to_json())?;
        assert_eq!(restored.resolve_theme().color(Chart1), theme.color(Canvas));
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == Chart1
                && issue.background() == Canvas
                && issue.required() == minimum
        }));
    }
    Ok(())
}
