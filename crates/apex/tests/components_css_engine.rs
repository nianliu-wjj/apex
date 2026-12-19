//! Integration tests for the full CSS engine (`apex::components::css`):
//! - Selectors (type, class, id, attribute, pseudo-class, descendant/child/adjacent combinators)
//! - Cascade (specificity `(a,b,c)`, source order, `!important`, inheritance, `--var` / `var()`)
//! - Media queries (`@media (min-width)`, `prefers-color-scheme`, `prefers-reduced-motion`)
//! - CSS `@keyframes` animations (length & color interpolation, `alternate`, `reduced_motion`)
//! - End-to-end `ComputedStyle::apply_to(Element)` rendering into `Ui` + `Scene`

use apex::components::css::{ColorScheme, CssValue, MediaEnv, StyleNode, StyleSheet};
use apex::components::{Element, Ui};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn css_selectors_specificity_important_inheritance_and_variables_cascade_correctly()
-> Result<(), Box<dyn std::error::Error>> {
    let css = r#"
        /* Base variables and cascade rules */
        root {
            --brand: #1e88e5;
            color: #222222;
            font-size: 14px;
        }
        button {
            padding: 6px;
            background-color: #cccccc;
            border-radius: 4px;
        }
        .card > button.primary[data-size="lg"]:hover {
            padding: 16px;
            background-color: var(--brand);
            border-radius: 10px;
        }
        #submit {
            padding: 20px;
        }
        button.override-pad {
            padding: 12px !important;
        }
        .header + button {
            gap: 8px;
        }
    "#;

    let sheet = StyleSheet::parse(css)?;
    let env = MediaEnv::with_all(1280.0, 720.0, 1.0, ColorScheme::Light, false);

    let root_node = StyleNode::new("root");
    let root_style = sheet.compute_style(&root_node, &[], None, &env, None, 0.0);
    assert_eq!(root_style.font_size(), Some(14.0));

    let card_node = StyleNode::new("div").with_class("card");
    let header_node = StyleNode::new("div").with_class("header");
    let btn_node = StyleNode::new("button")
        .with_id("submit")
        .with_class("primary")
        .with_class("override-pad")
        .with_attr("data-size", "lg")
        .with_hover(true);

    let btn_style = sheet.compute_style(
        &btn_node,
        &[&root_node, &card_node],
        Some(&header_node),
        &env,
        Some(&root_style),
        0.0,
    );

    // `!important` wins over `#submit` ID selector.
    assert_eq!(btn_style.padding(), Some(12.0));
    // Custom variable `--brand` inherited from root and resolved in `.card > button.primary[data-size="lg"]:hover`.
    assert_eq!(
        btn_style.background_color(),
        Some(Rgba::new(Color::rgb(0x1e, 0x88, 0xe5), 255))
    );
    assert_eq!(btn_style.border_radius(), Some(10.0));
    // Adjacent sibling `.header + button` matched.
    assert_eq!(btn_style.gap(), Some(8.0));
    // Inherited font-size from root.
    assert_eq!(btn_style.font_size(), Some(14.0));
    Ok(())
}

#[test]
fn css_media_queries_adapt_to_viewport_color_scheme_and_reduced_motion()
-> Result<(), Box<dyn std::error::Error>> {
    let css = r#"
        .panel {
            width: 320px;
            background-color: #ffffff;
        }
        @media (min-width: 800px) and (prefers-color-scheme: dark) {
            .panel {
                width: 640px;
                background-color: #181c24;
            }
        }
    "#;

    let sheet = StyleSheet::parse(css)?;
    let panel = StyleNode::new("div").with_class("panel");

    let mobile_light = MediaEnv::with_all(400.0, 800.0, 2.0, ColorScheme::Light, false);
    let s_light = sheet.compute_style(&panel, &[], None, &mobile_light, None, 0.0);
    assert_eq!(s_light.width(), Some(320.0));
    assert_eq!(
        s_light.background_color(),
        Some(Rgba::new(Color::rgb(255, 255, 255), 255))
    );

    let desktop_dark = MediaEnv::with_all(1440.0, 900.0, 2.0, ColorScheme::Dark, false);
    let s_dark = sheet.compute_style(&panel, &[], None, &desktop_dark, None, 0.0);
    assert_eq!(s_dark.width(), Some(640.0));
    assert_eq!(
        s_dark.background_color(),
        Some(Rgba::new(Color::rgb(0x18, 0x1c, 0x24), 255))
    );
    Ok(())
}

#[test]
fn css_keyframes_animate_lengths_and_colors_and_apply_to_apex_element()
-> Result<(), Box<dyn std::error::Error>> {
    let css = r#"
        @keyframes pulse {
            from {
                width: 100px;
                background-color: rgba(0, 0, 0, 1.0);
            }
            to {
                width: 200px;
                background-color: rgba(200, 100, 50, 1.0);
            }
        }
        .box {
            height: 60px;
            animation: pulse 1000ms infinite alternate;
        }
    "#;

    let sheet = StyleSheet::parse(css)?;
    let node = StyleNode::new("div").with_class("box");
    let env = MediaEnv::with_all(800.0, 600.0, 1.0, ColorScheme::Light, false);

    // At 500ms (halfway): width = 150px, background = rgb(100, 50, 25).
    let mid = sheet.compute_style(&node, &[], None, &env, None, 500.0);
    assert_eq!(mid.width(), Some(150.0));
    assert_eq!(
        mid.background_color(),
        Some(Rgba::new(Color::rgb(100, 50, 25), 255))
    );

    // At 1500ms (second iteration in `alternate` mode -> halfway back): width = 150px.
    let alt = sheet.compute_style(&node, &[], None, &env, None, 1500.0);
    assert_eq!(alt.width(), Some(150.0));

    // Under `prefers-reduced-motion: reduce`, snaps immediately to target keyframe (`to`).
    let reduced_env = MediaEnv::with_all(800.0, 600.0, 1.0, ColorScheme::Light, true);
    let snapped = sheet.compute_style(&node, &[], None, &reduced_env, None, 100.0);
    assert_eq!(snapped.width(), Some(200.0));
    assert_eq!(snapped.property("height"), Some(&CssValue::Length(60.0)));

    // Apply computed CSS style directly to an Apex Element and sync into Scene.
    let el = mid.apply_to(Element::text("CSS Styled"));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, el)?;
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    assert!(scene.revision() > 0);
    Ok(())
}
