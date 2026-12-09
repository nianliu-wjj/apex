//! Navigation surfaces retain tab identities, disabled state, and command indices.

use anyhow::Context as _;
use apex_components::widgets::inputs::{TabItem, TabsModel};
use apex_components::widgets::navigation::{navigation_view, pivot, selector_bar};
use apex_components::{ColorToken, Element, ThemeDocument, TokenSet, Ui, UiConfig};
use apex_core::{Color, PhysicalSize};
use apex_scene::{Fill, Primitive, Scene};
use apex_text::TextSystem;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn selector_pivot_and_side_navigation_dispatch_original_indices_and_skip_disabled_tabs()
-> Result<(), Box<dyn std::error::Error>> {
    let model = TabsModel::new(
        vec![
            TabItem::new("first", "First"),
            TabItem::new("disabled", "Disabled").disabled(true),
            TabItem::new("last", "Last"),
        ],
        0,
    );
    let config = UiConfig::default();
    for surface in 0..3 {
        let actions = Rc::new(RefCell::new(Vec::new()));
        let record = Rc::clone(&actions);
        let callback = move |index| record.borrow_mut().push(index);
        let view = match surface {
            0 => selector_bar(&model, &config, callback),
            1 => pivot(
                &model,
                Element::text("panel").key("panel"),
                &config,
                callback,
            ),
            _ => navigation_view(
                &model,
                Element::text("panel").key("panel"),
                &config,
                callback,
            ),
        };
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(&mut scene, view)?;
        ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
        let first = ui.find_by_key("first").ok_or("first tab")?;
        let disabled = ui.find_by_key("disabled").ok_or("disabled tab")?;
        let last = ui.find_by_key("last").ok_or("last tab")?;
        assert_eq!(ui.label(first), Some("First"));
        assert_eq!(ui.is_disabled(disabled), Some(true));
        assert!(!ui.activate(disabled));
        assert!(!ui.focus(Some(disabled)));
        assert!(ui.activate(last));
        assert!(ui.activate(first));
        assert_eq!(actions.borrow().as_slice(), [2, 0]);
        if surface > 0 {
            assert_eq!(
                ui.label(ui.find_by_key("panel").ok_or("panel")?),
                Some("panel")
            );
        }
    }
    Ok(())
}

#[test]
#[expect(clippy::print_stdout, reason = "report measured Sidebar contrast")]
fn sidebar_surface_meets_contrast_and_paints_the_rail_in_three_modes() -> anyhow::Result<()> {
    let seed = Color::rgb(0, 95, 184);
    let model = TabsModel::new(
        vec![
            TabItem::new("current", "Current"),
            TabItem::new("other", "Other"),
        ],
        0,
    );
    let config = UiConfig::default();
    let mut text = TextSystem::without_system_fonts();
    text.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, text)?;
    for (mut doc, palette, threshold) in [
        (
            ThemeDocument::derive_from_seed("light", seed, false),
            0xf1f4f9,
            4.5,
        ),
        (
            ThemeDocument::derive_from_seed("dark", seed, true),
            0x181b24,
            4.5,
        ),
        (
            ThemeDocument::derive_high_contrast("high-contrast", seed),
            0x08090d,
            7.0,
        ),
    ] {
        let token = ColorToken::Sidebar;
        let original = doc.resolve_theme();
        assert_eq!(original.color(token).rgb32(), palette);
        let ratio = original
            .color(ColorToken::Text)
            .contrast_ratio(original.color(token));
        println!("sidebar #{palette:06x}: normal text {ratio:.4}:1 (required {threshold}:1)");
        assert!(ratio >= threshold);
        let css = format!("--apex-color-sidebar: #{palette:06x};");
        assert!(doc.to_css_vars().contains(&css));
        assert!(
            TokenSet::default_light()
                .to_css_vars(&original)
                .contains(&css)
        );
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.background() == token)
        );

        let override_color = original.color(ColorToken::Text);
        doc.set_override(token, override_color);
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == ColorToken::Text
                && issue.background() == token
                && issue.required() == threshold
        }));
        assert_eq!(restored.resolve_theme().color(token), override_color);
        for theme in [original, restored.resolve_theme()] {
            ui.set_view(
                &mut scene,
                navigation_view(&model, Element::text("Panel").key("panel"), &config, |_| {})
                    .theme(theme),
            )?;
            ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
            let root = ui.view().context("navigation view")?;
            let rail = *ui
                .children(root)
                .and_then(|children| children.first())
                .context("rail")?;
            let panel = ui.find_by_key("panel").context("destination panel")?;
            let inactive = ui.find_by_key("other").context("inactive destination")?;
            let rail_bounds = ui.bounds(rail).context("rail bounds")?;
            assert!(rail_bounds.edges()[2] <= ui.bounds(panel).context("panel bounds")?.edges()[0]);
            let paint = scene.paint_items();
            for bounds in [rail_bounds, ui.bounds(inactive).context("inactive bounds")?] {
                assert!(
                    paint
                        .iter()
                        .any(|item| matches!(item.draw(), Primitive::Quad(q)
                    if q.bounds() == bounds && q.fill() == Fill::Solid(theme.color(token).into())))
                );
            }
        }
    }
    Ok(())
}
