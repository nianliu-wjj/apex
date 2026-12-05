//! Golden snapshot for the built-in light and dark palettes.

use std::fmt::Write as _;

use apex_components::{ColorToken, Theme};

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
