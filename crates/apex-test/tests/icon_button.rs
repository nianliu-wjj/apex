//! Exercises the dedicated icon button through the software renderer.

use std::{cell::Cell, rc::Rc, time::Duration};

use apex::components::{
    ColorToken, Element, Role, UiConfig,
    widgets::{BaseState, IconButtonShape, WidgetSize, icon_button_view},
};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

const BASE: BaseState = BaseState::new();
const STATES: [(&str, BaseState, ColorToken); 8] = [
    ("default", BASE, ColorToken::Subtle),
    ("hover", BASE.with_hovered(true), ColorToken::SubtleHover),
    ("active", BASE.with_pressed(true), ColorToken::SubtlePressed),
    ("focus", BASE, ColorToken::Subtle),
    ("disabled", BASE.with_disabled(true), ColorToken::Disabled),
    ("loading", BASE.with_loading(true), ColorToken::Disabled),
    ("error", BASE.with_invalid(true), ColorToken::Danger),
    ("selected", BASE.with_selected(true), ColorToken::Selected),
];
const SIZES: [(WidgetSize, usize); 3] = [
    (WidgetSize::Sm, 24),
    (WidgetSize::Md, 32),
    (WidgetSize::Lg, 40),
];
const WIDTH: usize = 420;
const BACKGROUND: Color = Color::rgb(1, 2, 3);

#[test]
fn icon_button_three_sizes_eight_states_keep_bounds_and_activation_rules()
-> Result<(), Box<dyn std::error::Error>> {
    let config = UiConfig::default();
    let theme = config.theme();
    let hits = Rc::new(Cell::new(0));
    let mut harness = Harness::new(
        PhysicalSize::new(WIDTH as u32, 150),
        1.0,
        BACKGROUND,
        Reactive::default(),
        {
            let hits = hits.clone();
            move || {
                Element::column(SIZES.into_iter().map(|(size, side)| {
                    Element::row(STATES.into_iter().map(|(name, state, _)| {
                        let hits = hits.clone();
                        icon_button_view(
                            "X",
                            &format!("{side}-{name}"),
                            size,
                            if side == 32 {
                                IconButtonShape::Circle
                            } else {
                                IconButtonShape::Square
                            },
                            state,
                            &config,
                            move || hits.set(hits.get() + 1),
                        )
                        .unwrap_or_else(|_| Element::text("invalid icon button fixture"))
                    }))
                    .gap(8.0)
                }))
                .gap(8.0)
                .padding(8.0)
            }
        },
    )?;
    let mut focus_points = Vec::new();
    let mut disabled_points = Vec::new();
    for (_, side) in SIZES {
        for (name, _, token) in STATES {
            let query = harness.query()?;
            let label = format!("{side}-{name}");
            let id = query.find_by_label(&label).ok_or("icon button label")?;
            let bounds = query.bounds(id).ok_or("icon button bounds")?;
            assert_eq!(query.role(id), Some(Role::Button));
            assert_eq!(bounds.size(), [side as f32; 2], "{label}");
            let [left, top, ..] = bounds.edges();
            let (x, y, center) = (left as usize, top as usize, side / 2);
            let fill = theme.color(token).rgb32();
            let pixels = harness.pixels();
            assert_eq!(pixels[(y + center) * WIDTH + x + 2], fill, "{label}");
            assert_eq!(
                pixels[y * WIDTH + x],
                if side == 32 { BACKGROUND.rgb32() } else { fill },
                "{label}"
            );
            assert!(
                (y + center - 6..=y + center + 6).any(|row| {
                    let start = row * WIDTH + x + center - 6;
                    pixels[start..start + 13].iter().any(|&pixel| pixel != fill)
                }),
                "{label}: there must be ink in the center, not just a background"
            );
            let center_point = Point::new(
                f64::from(left) + center as f64,
                f64::from(top) + center as f64,
            );
            match name {
                "focus" => focus_points.push((center_point, (y + center) * WIDTH + x)),
                "disabled" | "loading" => disabled_points.push(center_point),
                _ => {}
            }
        }
    }
    for (point, ring_sample) in focus_points {
        harness.click(point)?;
        assert_eq!(
            harness.pixels()[ring_sample],
            theme.color(ColorToken::Focus).rgb32()
        );
    }
    assert_eq!(hits.get(), 3);
    for point in disabled_points {
        harness.click(point)?;
    }
    assert_eq!(hits.get(), 3);
    harness.advance(Duration::from_secs(1));
    assert!(!harness.run_frame()?);
    Ok(())
}
