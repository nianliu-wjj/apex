//! Software layout and nested-content behavior for the Thing recipe.

use std::{cell::Cell, rc::Rc};

use apex::components::{
    Direction, Element, Role, UiConfig,
    widgets::{Thing, key_value},
};
use apex::core::{Color, PhysicalSize, Point};
use apex_test::Harness;

#[test]
fn thing_places_heading_description_and_key_value_in_both_indent_modes()
-> Result<(), Box<dyn std::error::Error>> {
    for direction in [Direction::Ltr, Direction::Rtl] {
        for indented in [true, false] {
            let activated = Rc::new(Cell::new(0));
            let mut harness = Harness::new(
                PhysicalSize::new(320, 240),
                1.0,
                Color::rgb(255, 255, 255),
                Default::default(),
                {
                    let activated = Rc::clone(&activated);
                    move || {
                        let config = UiConfig::default();
                        let hit = Rc::clone(&activated);
                        Thing::new("Display")
                            .with_description("Active monitor")
                            .with_leading(Element::fixed_text("Star", 32.0, 32.0))
                            .with_content(
                                Element::column([
                                    key_value("Refresh rate", "180 Hz", &config),
                                    Element::button("Identify", move || hit.set(hit.get() + 1)),
                                ]),
                                indented,
                            )
                            .view(&config)
                            .width(300.0)
                            .direction(direction)
                    }
                },
            )?;
            let query = harness.query()?;
            let bounds = |name| {
                query
                    .find_by_label(name)
                    .and_then(|id| query.bounds(id))
                    .map(|rect| rect.edges())
                    .ok_or("missing bounds")
            };
            let title = query.find_by_label("Display").ok_or("heading")?;
            assert_eq!(query.role(title), Some(Role::Heading));
            assert!(query.find_by_label("180 Hz").is_some());
            let start = if direction == Direction::Ltr { 0 } else { 2 };
            let heading = bounds("Display")?;
            let lead = bounds("Star")?;
            let description = bounds("Active monitor")?;
            let detail = bounds("Refresh rate")?;
            let button = bounds("Identify")?;
            assert_eq!(heading[start], description[start]);
            assert_ne!(heading[start], lead[start]);
            assert!(heading[3] <= description[1] && description[3] <= detail[1]);
            assert_eq!(
                button[start],
                if indented {
                    heading[start]
                } else {
                    lead[start]
                }
            );
            let point = |[left, top, right, bottom]: [f32; 4]| {
                Point::new(
                    f64::from((left + right) / 2.0),
                    f64::from((top + bottom) / 2.0),
                )
            };
            harness.click(point(heading))?;
            assert_eq!(activated.get(), 0);
            harness.click(point(button))?;
            assert_eq!(activated.get(), 1);
        }
    }
    Ok(())
}
