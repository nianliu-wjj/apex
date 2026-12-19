//! Panel composition and parent-controlled mounting in the software harness.

use std::{cell::Cell, rc::Rc};

use apex::components::{
    Element, Event, Role, TextCommand, UiConfig,
    widgets::{PanelModel, panel_view},
};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

#[test]
fn panel_disclosure_requests_visibility_without_owning_body_state()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let expanded = graph.signal(false);
    let saved = graph.signal(String::from("original"));
    let request = Rc::new(Cell::new(None));
    let mut harness = Harness::new(
        PhysicalSize::new(320, 240),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let (expanded, saved, request) = (expanded.clone(), saved.clone(), Rc::clone(&request));
            move || {
                let (expanded, saved, request) =
                    (expanded.clone(), saved.clone(), Rc::clone(&request));
                Element::component(move |_| {
                    let config = UiConfig::default();
                    let request = Rc::clone(&request);
                    Element::column([
                        panel_view(
                            "Settings",
                            Element::column([
                                Element::text_input("Profile", saved.get(), {
                                    let saved = saved.clone();
                                    move |value| {
                                        saved.set(value);
                                    }
                                }),
                                Element::text(saved.get()),
                            ]),
                            PanelModel::Collapsible {
                                expanded: expanded.get(),
                                on_toggle: Event::new(move |next| request.set(Some(next))),
                            },
                            &config,
                        ),
                        panel_view(
                            "About",
                            Element::text("Build details"),
                            PanelModel::Static,
                            &config,
                        ),
                    ])
                })
            }
        },
    )?;
    let query = harness.query()?;
    let header = query.find_by_label("Settings").ok_or("panel toggle")?;
    let heading = query.find_by_label("About").ok_or("static heading")?;
    assert_eq!(query.role(header), Some(Role::Button));
    assert_eq!(query.role(heading), Some(Role::Heading));
    assert!(query.find_by_label("Build details").is_some());
    assert!(query.find_by_label("Profile").is_none());
    let [left, top, right, bottom] = query.bounds(header).ok_or("button bounds")?.edges();
    let click = Point::new(
        f64::from((left + right) / 2.0),
        f64::from((top + bottom) / 2.0),
    );
    harness.click(click)?;
    assert_eq!(request.take(), Some(true));
    assert!(harness.query()?.find_by_label("Profile").is_none());

    expanded.set(true);
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    let input = query.find_by_label("Profile").ok_or("mounted body")?;
    let [left, top, ..] = query.bounds(input).ok_or("input bounds")?.edges();
    harness.click(Point::new(f64::from(left) + 8.0, f64::from(top) + 16.0))?;
    harness.edit_text(TextCommand::SelectAll)?;
    assert!(harness.edit_text(TextCommand::Insert("updated"))?);
    assert_eq!(saved.get(), "updated");
    harness.click(click)?;
    assert_eq!(request.take(), Some(false));
    assert!(harness.query()?.find_by_label("Profile").is_some());
    expanded.set(false);
    assert!(harness.run_frame()?);
    assert!(harness.query()?.find_by_label("Profile").is_none());
    expanded.set(true);
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert_eq!(query.find_by_label("Settings"), Some(header));
    assert!(query.find_by_label("Profile").is_some());
    assert!(query.find_by_label("updated").is_some());
    Ok(())
}
