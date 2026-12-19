//! Exercises civil-day grouping and the agenda's select/add behavior in the software harness.

use std::cell::RefCell;
use std::rc::Rc;

use apex::components::widgets::{AgendaEntry, AgendaEvent, AgendaView, CalendarDate};
use apex::components::{Element, Role};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Events = Rc<RefCell<Vec<AgendaEvent>>>;

fn build(
    graph: Reactive,
    model: AgendaView,
    events: Events,
) -> Result<Harness, apex_test::HarnessError> {
    Harness::new(
        PhysicalSize::new(320, 240),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        move || {
            let (model, events) = (model.clone(), Rc::clone(&events));
            Element::component(move |_| {
                let events = Rc::clone(&events);
                model.view(move |event| events.borrow_mut().push(event))
            })
        },
    )
}

fn click(harness: &mut Harness, label: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let query = harness.query()?;
    let id = query
        .find_by_label(label)
        .ok_or_else(|| format!("missing {label}"))?;
    let [l, t, r, b] = query.bounds(id).ok_or("bounds")?.edges();
    Ok(harness.click(Point::new(f64::from(l + r) / 2.0, f64::from(t + b) / 2.0))?)
}

#[test]
fn agenda_groups_unsorted_entries_by_civil_date_and_routes_pointer_selection() -> TestResult {
    let graph = Reactive::default();
    let leap = CalendarDate::new(2024, 2, 29).ok_or("leap day")?;
    let next = CalendarDate::new(2024, 3, 1).ok_or("next day")?;
    let model = AgendaView::new(
        &graph,
        [
            AgendaEntry::new(next, "After midnight"),
            AgendaEntry::new(leap, "Morning"),
            AgendaEntry::new(leap, "Evening"),
        ],
        Some(next),
    );
    let events = Events::default();
    let mut harness = build(graph, model.clone(), Rc::clone(&events))?;
    let query = harness.query()?;
    assert!(query.find_by_role(Role::VirtualList).is_some());
    assert!(query.find_by_label("No events scheduled").is_none());
    let mut top = -1.0;
    for (text, role) in [
        ("2024-02-29", Role::Heading),
        ("Morning", Role::ListItem),
        ("Evening", Role::ListItem),
        ("2024-03-01", Role::Heading),
        ("After midnight", Role::ListItem),
    ] {
        let row = query.find_by_label(text).ok_or(text)?;
        assert_eq!(query.role(row), Some(role));
        let y = query.bounds(row).ok_or("row bounds")?.edges()[1];
        assert!(y > top, "{text} appears out of order");
        top = y;
    }
    let old_pixels = harness.pixels().to_vec();
    assert!(click(&mut harness, "Evening")?);
    assert_eq!(model.selected_date(), Some(leap));
    assert_ne!(harness.pixels(), old_pixels);
    assert!(click(&mut harness, "2024-03-01")?);
    assert!(click(&mut harness, "Add event")?);
    assert_eq!(model.selected_date(), Some(next));
    assert_eq!(
        *events.borrow(),
        [
            AgendaEvent::Select(leap),
            AgendaEvent::Select(next),
            AgendaEvent::Add(next)
        ]
    );
    Ok(())
}

#[test]
fn agenda_empty_view_retains_external_selection_and_disabled_add() -> TestResult {
    let graph = Reactive::default();
    let date = CalendarDate::new(2025, 1, 1).ok_or("date")?;
    let model = AgendaView::new(&graph, [], None);
    let events = Events::default();
    let mut harness = build(graph, model.clone(), Rc::clone(&events))?;
    let query = harness.query()?;
    assert_eq!(
        query.find_by_role(Role::Status),
        query.find_by_label("No events scheduled")
    );
    assert!(query.find_by_role(Role::Status).is_some());
    assert!(query.find_by_role(Role::Heading).is_none());
    let _ = click(&mut harness, "Add event")?;
    assert!(events.borrow().is_empty());
    model.set_selected_date(Some(date));
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert!(query.find_by_label("2025-01-01").is_some());
    assert!(query.find_by_role(Role::Status).is_some());
    assert!(events.borrow().is_empty());
    assert!(click(&mut harness, "Add event")?);
    model.replace_entries([AgendaEntry::new(date, "New entry")]);
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert!(query.find_by_label("New entry").is_some());
    assert!(query.find_by_role(Role::Status).is_none());
    assert_eq!(model.selected_date(), Some(date));
    model.replace_entries([]);
    model.set_selected_date(None);
    assert!(harness.run_frame()?);
    assert!(harness.query()?.find_by_role(Role::Heading).is_none());
    let _ = click(&mut harness, "Add event")?;
    assert_eq!(*events.borrow(), [AgendaEvent::Add(date)]);
    Ok(())
}
