//! Golden snapshot for the built-in light and dark palettes.

use std::fmt::Write as _;

use apex_components::widgets::{BaseState, ResolvedRecipe, Variant};
use apex_components::{ColorToken, ConfigOverrides, Theme, UiConfig, meets_wcag_aa};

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
