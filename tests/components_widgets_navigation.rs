//! Navigation surfaces retain tab identities, disabled state, and command indices.

use anyhow::Context as _;
use apex::components::widgets::inputs::{TabItem, TabsModel};
use apex::components::widgets::navigation::{navigation_view, pivot, selector_bar};
use apex::components::{
    AccessibilityState, ColorToken, Element, ThemeDocument, TokenSet, Ui, UiConfig,
};
use apex::core::{Color, PhysicalSize, Point, Rect};
use apex::scene::{Fill, Primitive, Scene};
use apex::text::TextSystem;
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
    let model = TabsModel::new(
        vec![
            TabItem::new("current", "fill"),
            TabItem::new("other", "illi"),
        ],
        0,
    );
    let config = UiConfig::default();
    let (mut scene, mut ui) = headless_navigation()?;
    for ((mut doc, threshold), palette) in sidebar_documents()
        .into_iter()
        .zip([0xf1f4f9, 0x181b24, 0x08090d])
    {
        let token = ColorToken::Sidebar;
        let original = doc.resolve_theme();
        assert_eq!(original.color(token).rgb32(), palette);
        let ratio = original
            .color(ColorToken::SidebarForeground)
            .contrast_ratio(original.color(token));
        println!("sidebar #{palette:06x}: normal text {ratio:.4}:1 (required {threshold}:1)");
        assert!(ratio >= threshold);
        assert_css(&doc, "sidebar", palette);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.background() == token)
        );

        let override_color = original.color(ColorToken::SidebarForeground);
        doc.set_override(token, override_color);
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == ColorToken::SidebarForeground
                && issue.background() == token
                && issue.required() == threshold
        }));
        assert_eq!(restored.resolve_theme().color(token), override_color);
        for theme in [original, restored.resolve_theme()] {
            ui.set_view(
                &mut scene,
                navigation_view(&model, Element::text("fill").key("panel"), &config, |_| {})
                    .theme(theme),
            )?;
            ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
            let panel = ui.find_by_key("panel").context("destination panel")?;
            let inactive = ui.find_by_key("other").context("inactive destination")?;
            let rail_bounds = rail_bounds(&ui)?;
            assert!(rail_bounds.edges()[2] <= ui.bounds(panel).context("panel bounds")?.edges()[0]);
            for bounds in [rail_bounds, ui.bounds(inactive).context("inactive bounds")?] {
                assert_fill(&scene, bounds, theme.color(token));
            }
        }
    }
    Ok(())
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report measured SidebarForeground contrast"
)]
fn sidebar_foreground_meets_contrast_and_reaches_navigation_glyphs() -> anyhow::Result<()> {
    let model = TabsModel::new(
        vec![
            TabItem::new("current", "fill"),
            TabItem::new("other", "illi"),
            TabItem::new("disabled", "fill fill").disabled(true),
        ],
        0,
    );
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let (mut scene, mut ui) = headless_navigation()?;
    let token = ColorToken::SidebarForeground;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0x242f41, 0xe0e8f6, 0xfffce2])
    {
        let original = doc.resolve_theme();
        assert_eq!(original.color(token).rgb32(), palette);
        assert_css(&doc, "sidebar-foreground", palette);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token)
        );

        doc.set_override(token, original.color(ColorToken::Sidebar));
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == token
                && issue.background() == ColorToken::Sidebar
                && issue.required() == required
        }));
        for (theme, measure) in [(original, true), (restored.resolve_theme(), false)] {
            ui.pointer_style(None, None);
            ui.set_view(
                &mut scene,
                navigation_view(&model, Element::text("fill"), &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            let other = ui.find_by_key("other").context("other destination")?;
            let bounds = ui.bounds(other).context("other bounds")?;
            let point = rect_center(bounds);
            for (position, capture, bg, fg) in [
                (None, None, ColorToken::Sidebar, token),
                (
                    Some(point),
                    None,
                    ColorToken::SidebarAccent,
                    ColorToken::SidebarAccentForeground,
                ),
                (Some(point), Some(other), ColorToken::SubtlePressed, token),
            ] {
                ui.pointer_style(position, capture);
                ui.sync(&mut scene, viewport, 1.0)?;
                let ink = theme.color(fg);
                assert_label_tint(&scene, bounds, ink).with_context(|| format!("{bg:?}"))?;
                let fill = theme.color(bg);
                assert_fill(&scene, bounds, fill);
                if measure && fg == token {
                    let ratio = ink.contrast_ratio(fill);
                    println!(
                        "sidebar-foreground #{palette:06x} on {bg:?}: {ratio:.4}:1 (required {required}:1)"
                    );
                    assert!(ratio >= required);
                }
            }
            for (key, fg) in [
                ("current", ColorToken::SidebarPrimaryForeground),
                ("disabled", ColorToken::OnDisabled),
            ] {
                let bounds = ui
                    .find_by_key(key)
                    .and_then(|id| ui.bounds(id))
                    .with_context(|| format!("{key} bounds"))?;
                assert_label_tint(&scene, bounds, theme.color(fg))?;
            }
            ui.pointer_style(None, None);
            ui.set_view(
                &mut scene,
                selector_bar(&model, &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            let bounds = ui
                .find_by_key("other")
                .and_then(|id| ui.bounds(id))
                .context("selector bounds")?;
            assert_label_tint(&scene, bounds, theme.color(ColorToken::Text))?;
        }
    }
    Ok(())
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report measured SidebarPrimary contrast"
)]
fn sidebar_primary_marks_only_selected_destination_in_three_modes() -> anyhow::Result<()> {
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let (mut scene, mut ui) = headless_navigation()?;
    let token = ColorToken::SidebarPrimary;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0x9fbfec, 0x365782, 0x003e5e])
    {
        let original = doc.resolve_theme();
        let label = original.color(ColorToken::SidebarPrimaryForeground);
        assert_eq!(original.color(token).rgb32(), palette);
        let ratio = label.contrast_ratio(original.color(token));
        println!(
            "sidebar-primary #{palette:06x}: selected text {ratio:.4}:1 (required {required}:1)"
        );
        assert!(ratio >= required);
        assert_css(&doc, "sidebar-primary", palette);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.background() == token)
        );
        doc.set_override(token, label);
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == ColorToken::SidebarPrimaryForeground
                && issue.background() == token
                && issue.required() == required
        }));
        for theme in [original, restored.resolve_theme()] {
            let mut model = TabsModel::new(
                vec![
                    TabItem::new("first", "fill"),
                    TabItem::new("second", "illi"),
                    TabItem::new("disabled", "fill fill").disabled(true),
                ],
                0,
            );
            for (index, selected, inactive) in [(0, "first", "second"), (1, "second", "first")] {
                assert!(model.activate(index));
                assert!(!model.activate(2));
                ui.set_view(
                    &mut scene,
                    navigation_view(&model, Element::text("fill"), &config, |_| {}).theme(theme),
                )?;
                ui.sync(&mut scene, viewport, 1.0)?;
                for (key, fill) in [
                    (selected, token),
                    (inactive, ColorToken::Sidebar),
                    ("disabled", ColorToken::Disabled),
                ] {
                    let id = ui
                        .find_by_key(key)
                        .with_context(|| format!("{key} destination"))?;
                    let bounds = ui.bounds(id).with_context(|| format!("{key} bounds"))?;
                    assert_fill(&scene, bounds, theme.color(fill));
                    if key == selected {
                        assert_eq!(
                            ui.accessibility_state(id),
                            Some(AccessibilityState::Selected(true))
                        );
                        assert_label_tint(&scene, bounds, label)?;
                    }
                }
            }
            ui.set_view(
                &mut scene,
                selector_bar(&model, &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            let selected = ui
                .find_by_key("second")
                .and_then(|id| ui.bounds(id))
                .context("selector bounds")?;
            assert_fill(&scene, selected, theme.color(ColorToken::Selected));
        }
    }
    Ok(())
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report measured SidebarPrimaryForeground contrast"
)]
fn sidebar_primary_foreground_isolates_selected_glyphs_in_three_modes() -> anyhow::Result<()> {
    let model = TabsModel::new(
        vec![
            TabItem::new("current", "fill"),
            TabItem::new("other", "illi"),
            TabItem::new("disabled", "fill fill").disabled(true),
        ],
        0,
    );
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let (mut scene, mut ui) = headless_navigation()?;
    let token = ColorToken::SidebarPrimaryForeground;
    let background = ColorToken::SidebarPrimary;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0x16223a, 0xf3f8ff, 0xf6feff])
    {
        let original = doc.resolve_theme();
        let ink = original.color(token);
        let fill = original.color(background);
        assert_eq!(ink.rgb32(), palette);
        let ratio = ink.contrast_ratio(fill);
        println!("sidebar-primary-foreground #{palette:06x}: {ratio:.4}:1 (required {required}:1)");
        assert!(ratio >= required);
        assert_css(&doc, "sidebar-primary-foreground", palette);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token)
        );
        doc.set_override(token, fill);
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == token
                && issue.background() == background
                && issue.required() == required
        }));
        for theme in [original, restored.resolve_theme()] {
            ui.set_view(
                &mut scene,
                navigation_view(&model, Element::text("fill"), &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            for (key, fg) in [
                ("current", token),
                ("other", ColorToken::SidebarForeground),
                ("disabled", ColorToken::OnDisabled),
            ] {
                let bounds = ui
                    .find_by_key(key)
                    .and_then(|id| ui.bounds(id))
                    .with_context(|| format!("{key} bounds"))?;
                assert_label_tint(&scene, bounds, theme.color(fg))?;
            }
            ui.set_view(
                &mut scene,
                selector_bar(&model, &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            let selected = ui
                .find_by_key("current")
                .and_then(|id| ui.bounds(id))
                .context("selected horizontal item bounds")?;
            assert_label_tint(&scene, selected, theme.color(ColorToken::OnSelected))?;
        }
    }
    Ok(())
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report measured SidebarAccent contrast"
)]
fn sidebar_accent_colors_hover_without_changing_pressed_or_disabled_fill() -> anyhow::Result<()> {
    let model = TabsModel::new(
        vec![
            TabItem::new("current", "fill"),
            TabItem::new("disabled", "illi").disabled(true),
        ],
        0,
    );
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let (mut scene, mut ui) = headless_navigation()?;
    let token = ColorToken::SidebarAccent;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0xd4e3f7, 0x293f60, 0x19364f])
    {
        let original = doc.resolve_theme();
        let foreground = ColorToken::SidebarAccentForeground;
        assert_eq!(original.color(token).rgb32(), palette);
        assert_css(&doc, "sidebar-accent", palette);
        let ratio = original
            .color(foreground)
            .contrast_ratio(original.color(token));
        println!("sidebar-accent #{palette:06x}: {ratio:.4}:1 (required {required}:1)");
        assert!(ratio >= required);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.background() == token)
        );
        doc.set_override(token, original.color(foreground));
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == foreground
                && issue.background() == token
                && issue.required() == required
        }));
        for theme in [original, restored.resolve_theme()] {
            for (view, idle, hover) in [
                (
                    navigation_view(&model, Element::text("fill"), &config, |_| {}),
                    ColorToken::SidebarPrimary,
                    token,
                ),
                (
                    selector_bar(&model, &config, |_| {}),
                    ColorToken::Selected,
                    ColorToken::SubtleHover,
                ),
            ] {
                ui.pointer_style(None, None);
                ui.set_view(&mut scene, view.theme(theme))?;
                ui.sync(&mut scene, viewport, 1.0)?;
                let current = ui.find_by_key("current").context("current destination")?;
                let bounds = ui.bounds(current).context("current bounds")?;
                let point = rect_center(bounds);
                let disabled = ui
                    .find_by_key("disabled")
                    .and_then(|id| ui.bounds(id))
                    .context("disabled bounds")?;
                for (position, capture, fill) in [
                    (Some(point), None, hover),
                    (Some(point), Some(current), ColorToken::SubtlePressed),
                    (Some(rect_center(disabled)), None, idle),
                ] {
                    ui.pointer_style(position, capture);
                    ui.sync(&mut scene, viewport, 1.0)?;
                    assert_fill(&scene, bounds, theme.color(fill));
                    assert_fill(&scene, disabled, theme.color(ColorToken::Disabled));
                }
            }
        }
    }
    Ok(())
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report measured SidebarAccentForeground contrast"
)]
fn sidebar_accent_foreground_styles_only_hovered_sidebar_text() -> anyhow::Result<()> {
    let model = TabsModel::new(
        vec![
            TabItem::new("active", "fill"),
            TabItem::new("disabled", "illi").disabled(true),
        ],
        0,
    );
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let (mut scene, mut ui) = headless_navigation()?;
    let token = ColorToken::SidebarAccentForeground;
    let background = ColorToken::SidebarAccent;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0x1b335a, 0xf1f6ff, 0xecffda])
    {
        let original = doc.resolve_theme();
        let ink = original.color(token);
        let fill = original.color(background);
        assert_eq!(ink.rgb32(), palette);
        let ratio = ink.contrast_ratio(fill);
        println!("sidebar-accent-foreground #{palette:06x}: {ratio:.4}:1 (required {required}:1)");
        assert!(ratio >= required);
        assert_css(&doc, "sidebar-accent-foreground", palette);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token)
        );
        doc.set_override(token, fill);
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(
            restored
                .validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token
                    && issue.background() == background
                    && issue.required() == required)
        );
        for theme in [original, restored.resolve_theme()] {
            for (view, hover, pressed, idle) in [
                (
                    navigation_view(&model, Element::text("fill"), &config, |_| {}),
                    token,
                    ColorToken::SidebarForeground,
                    ColorToken::SidebarPrimaryForeground,
                ),
                (
                    selector_bar(&model, &config, |_| {}),
                    ColorToken::Text,
                    ColorToken::Text,
                    ColorToken::OnSelected,
                ),
            ] {
                ui.pointer_style(None, None);
                ui.set_view(&mut scene, view.theme(theme))?;
                ui.sync(&mut scene, viewport, 1.0)?;
                let active = ui.find_by_key("active").context("active item")?;
                let bounds = ui.bounds(active).context("active bounds")?;
                let disabled = ui
                    .find_by_key("disabled")
                    .and_then(|id| ui.bounds(id))
                    .context("disabled bounds")?;
                let pointer = Some(rect_center(bounds));
                for (position, capture, fg) in [
                    (pointer, None, hover),
                    (pointer, Some(active), pressed),
                    (Some(rect_center(disabled)), None, idle),
                ] {
                    ui.pointer_style(position, capture);
                    ui.sync(&mut scene, viewport, 1.0)?;
                    assert_label_tint(&scene, bounds, theme.color(fg))?;
                    assert_label_tint(&scene, disabled, theme.color(ColorToken::OnDisabled))?;
                }
            }
        }
    }
    Ok(())
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report measured SidebarBorder contrast"
)]
fn sidebar_border_outlines_only_the_rail_in_three_modes() -> anyhow::Result<()> {
    let model = TabsModel::new(vec![TabItem::new("current", "fill")], 0);
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let (mut scene, mut ui) = headless_navigation()?;
    let token = ColorToken::SidebarBorder;
    let background = ColorToken::Sidebar;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0x546783, 0xa5bbd7, 0xfff48a])
    {
        let original = doc.resolve_theme();
        let border = original.color(token);
        assert_eq!(border.rgb32(), palette);
        assert_css(&doc, "sidebar-border", palette);
        let ratio = border
            .contrast_ratio(original.color(background))
            .min(border.contrast_ratio(original.color(ColorToken::Canvas)));
        println!("sidebar-border #{palette:06x}: min {ratio:.4}:1 (required {required}:1)");
        assert!(ratio >= required);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token)
        );
        doc.set_override(token, original.color(background));
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(
            restored
                .validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token
                    && issue.background() == background
                    && issue.required() == required)
        );
        for theme in [original, restored.resolve_theme()] {
            ui.set_view(
                &mut scene,
                navigation_view(&model, Element::text("fill").key("panel"), &config, |_| {})
                    .background_token(ColorToken::Canvas)
                    .theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            let rail = rail_bounds(&ui)?;
            assert_fill(&scene, rail, theme.color(background));
            assert_outline(&scene, rail, 1.0, theme.color(token))?;
            let panel = ui
                .find_by_key("panel")
                .and_then(|id| ui.bounds(id))
                .context("panel bounds")?;
            let [l, t, r, _] = panel.edges();
            let top = Rect::from_edges(l, t, r, t + 1.0).context("panel top edge")?;
            assert!(!has_fill(&scene, top, theme.color(token)));
        }
    }
    Ok(())
}

#[test]
#[expect(clippy::print_stdout, reason = "report measured SidebarRing contrast")]
fn sidebar_ring_follows_enabled_focus_in_three_modes() -> anyhow::Result<()> {
    let model = TabsModel::new(
        vec![
            TabItem::new("current", "fill"),
            TabItem::new("disabled", "fill fill").disabled(true),
            TabItem::new("other", "illi"),
        ],
        0,
    );
    let (mut scene, mut ui) = headless_navigation()?;
    let config = UiConfig::default();
    let viewport = PhysicalSize::new(600, 200);
    let token = ColorToken::SidebarRing;
    for ((mut doc, required), palette) in sidebar_documents()
        .into_iter()
        .zip([0x233666, 0xfddd9d, 0xc4ff80])
    {
        let original = doc.resolve_theme();
        let ring = original.color(token);
        assert_eq!(ring.rgb32(), palette);
        assert_css(&doc, "sidebar-ring", palette);
        let ratio = [
            ColorToken::Sidebar,
            ColorToken::SidebarPrimary,
            ColorToken::SidebarAccent,
            ColorToken::SubtlePressed,
            ColorToken::FocusInner,
        ]
        .into_iter()
        .map(|bg| ring.contrast_ratio(original.color(bg)))
        .fold(f64::INFINITY, f64::min);
        println!("sidebar-ring #{palette:06x}: min {ratio:.4}:1 (required {required}:1)");
        assert!(ratio >= required);
        assert!(
            !doc.validate_contrast()
                .iter()
                .any(|issue| issue.foreground() == token)
        );
        doc.set_override(token, original.color(ColorToken::Sidebar));
        let restored = ThemeDocument::from_json(&doc.to_json()).map_err(anyhow::Error::msg)?;
        assert!(restored.validate_contrast().iter().any(|issue| {
            issue.foreground() == token
                && issue.background() == ColorToken::Sidebar
                && issue.required() == required
        }));
        for theme in [original, restored.resolve_theme()] {
            ui.focus(None);
            ui.set_view(
                &mut scene,
                navigation_view(&model, Element::text("fill"), &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            for (reverse, key) in [(false, "current"), (false, "other"), (true, "current")] {
                assert!(ui.focus_next(reverse));
                assert_eq!(ui.focused(), ui.find_by_key(key));
                let id = ui.focused().context("enabled navigation focus")?;
                let bounds = ui.bounds(id).context("focused item bounds")?;
                let [l, t, r, b] = bounds.edges();
                let inner = Rect::from_edges(l + 2.0, t + 2.0, r - 2.0, b - 2.0)
                    .context("inner focus ring bounds")?;
                ui.sync(&mut scene, viewport, 1.0)?;
                assert_outline(&scene, bounds, 2.0, theme.color(token))?;
                assert_outline(&scene, inner, 1.0, theme.color(ColorToken::FocusInner))?;
                for other in ["current", "disabled", "other"]
                    .into_iter()
                    .filter(|&k| k != key)
                {
                    let [l, t, r, _] = ui
                        .find_by_key(other)
                        .and_then(|id| ui.bounds(id))
                        .context("unfocused item bounds")?
                        .edges();
                    let strip = Rect::from_edges(l, t, r, t + 2.0).context("unfocused top edge")?;
                    assert!(
                        !has_fill(&scene, strip, theme.color(token)),
                        "ring on {other}"
                    );
                }
            }
            ui.focus(None);
            ui.set_view(
                &mut scene,
                selector_bar(&model, &config, |_| {}).theme(theme),
            )?;
            ui.sync(&mut scene, viewport, 1.0)?;
            assert!(ui.focus_next(false));
            ui.sync(&mut scene, viewport, 1.0)?;
            let bounds = ui
                .focused()
                .and_then(|id| ui.bounds(id))
                .context("horizontal focus bounds")?;
            assert_outline(&scene, bounds, 2.0, theme.color(ColorToken::Focus))?;
        }
    }
    Ok(())
}

fn rail_bounds(ui: &Ui) -> anyhow::Result<Rect> {
    ui.view()
        .and_then(|root| ui.children(root))
        .and_then(|nodes| nodes.first())
        .and_then(|&rail| ui.bounds(rail))
        .context("side navigation rail bounds")
}

fn assert_outline(scene: &Scene, bounds: Rect, width: f32, color: Color) -> anyhow::Result<()> {
    let [l, t, r, b] = bounds.edges();
    for edge in [
        [l, t, r, t + width],
        [l, b - width, r, b],
        [l, t + width, l + width, b - width],
        [r - width, t + width, r, b - width],
    ] {
        assert_fill(
            scene,
            Rect::from_edges(edge[0], edge[1], edge[2], edge[3]).context("outline test strip")?,
            color,
        );
    }
    Ok(())
}

fn rect_center(bounds: Rect) -> Point {
    let [left, top, right, bottom] = bounds.edges();
    Point::new(
        f64::from(left.midpoint(right)),
        f64::from(top.midpoint(bottom)),
    )
}

fn assert_css(doc: &ThemeDocument, name: &str, palette: u32) {
    let css = format!("--apex-color-{name}: #{palette:06x};");
    assert!(doc.to_css_vars().contains(&css));
    assert!(
        TokenSet::default_light()
            .to_css_vars(&doc.resolve_theme())
            .contains(&css)
    );
}

fn has_fill(scene: &Scene, bounds: Rect, color: Color) -> bool {
    scene.paint_items().iter().any(|item| {
        matches!(item.draw(),
            Primitive::Quad(q) if q.bounds() == bounds && q.fill() == &Fill::Solid(color.into())
        )
    })
}

fn assert_fill(scene: &Scene, bounds: Rect, color: Color) {
    assert!(
        has_fill(scene, bounds, color),
        "no {color:?} fill at {bounds:?}"
    );
}

fn assert_label_tint(scene: &Scene, bounds: Rect, color: Color) -> anyhow::Result<()> {
    let paint = scene.paint_items();
    let mut glyphs = paint.iter().filter_map(|item| match item.draw() {
        Primitive::Image(glyph) if glyph.bounds().intersect(bounds).is_some() => Some(glyph.tint()),
        _ => None,
    });
    assert_eq!(
        glyphs
            .next()
            .context("no glyph within the destination bounds")?,
        color.into()
    );
    assert!(glyphs.all(|tint| tint == color.into()));
    Ok(())
}

/// The trimmed Cantarell fixture covers the characters of the test labels "fill" and "illi".
fn headless_navigation() -> anyhow::Result<(Scene, Ui)> {
    let mut text = TextSystem::without_system_fonts();
    text.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut scene = Scene::default();
    let ui = Ui::new(&mut scene, text)?;
    Ok((scene, ui))
}

fn sidebar_documents() -> [(ThemeDocument, f64); 3] {
    let seed = Color::rgb(0, 95, 184);
    [
        (ThemeDocument::derive_from_seed("light", seed, false), 4.5),
        (ThemeDocument::derive_from_seed("dark", seed, true), 4.5),
        (
            ThemeDocument::derive_high_contrast("high-contrast", seed),
            7.0,
        ),
    ]
}
