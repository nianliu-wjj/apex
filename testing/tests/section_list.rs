//! Software projection and input for the grouped virtual list.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use apex::components::{Element, ListSection, Role, SectionList, SectionListEvent, UiError};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

const FIRST: usize = 100_000;
const CURSOR: Point = Point::new(40.0, 45.0);
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn section_list_pins_one_heading_and_pushes_it_at_the_next_group() -> TestResult {
    let graph = Reactive::default();
    let stick = graph.signal(true);
    let model = SectionList::new(
        &graph,
        vec![
            ListSection::new("a", "Alpha", FIRST),
            ListSection::new("b", "Beta", 100),
        ],
    )?;
    let built = Rc::new(Cell::new(0));
    let mut harness = Harness::new(
        PhysicalSize::new(320, 100),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let (built, stick) = (Rc::clone(&built), stick.clone());
            move || {
                let (built, model, stick) = (Rc::clone(&built), model.clone(), stick.clone());
                Element::component(move |_| {
                    let built = Rc::clone(&built);
                    Ok(model
                        .view(
                            20.0,
                            stick.get(),
                            move |group, row| {
                                built.set(built.get() + 1);
                                format!("row {group}/{row}")
                            },
                            |_| {},
                        )?
                        .height(80.0))
                })
            }
        },
    )?;
    let alpha = harness.query()?.find_by_label("Alpha").ok_or("Alpha")?;
    let initial = harness
        .query()?
        .bounds(alpha)
        .ok_or("initial heading bounds")?;
    let top = initial.edges()[1];
    assert_eq!(harness.query()?.role(alpha), Some(Role::Group));
    assert_eq!(initial.size()[0], 320.0);
    harness.advance(Duration::from_millis(16));
    assert!(harness.scroll(CURSOR, 10_000.0)?);
    let query = harness.query()?;
    assert_eq!(query.find_by_label("Alpha"), Some(alpha));
    assert_eq!(
        query
            .all_nodes()
            .into_iter()
            .filter(|&id| query.role(id) == Some(Role::Group))
            .count(),
        2 // implicit view root and the one pinned heading
    );
    assert_eq!(query.bounds(alpha).ok_or("pinned bounds")?.edges()[1], top);
    assert_eq!(
        query.hit_test(Point::new(40.0, f64::from(top) + 10.0)),
        Some(alpha)
    );
    assert!(query.find_by_label("row 0/0").is_none());
    assert!(harness.scroll(CURSOR, 1_990_010.0)?); // 10 px before Beta.
    let query = harness.query()?;
    let beta = query.find_by_label("Beta").ok_or("Beta")?;
    assert_eq!(query.bounds(alpha).ok_or("pushed")?.edges()[1], top - 10.0);
    assert_eq!(
        query.bounds(beta).ok_or("incoming heading")?.edges()[1],
        top + 10.0
    );
    assert!(harness.scroll(CURSOR, 40.0)?);
    assert_eq!(harness.query()?.find_by_label("Beta"), Some(beta));
    assert_eq!(
        harness
            .query()?
            .bounds(beta)
            .ok_or("new pinned heading")?
            .edges()[1],
        top
    );
    stick.set(false);
    assert!(harness.run_frame()?);
    assert_eq!(
        harness
            .query()?
            .bounds(beta)
            .ok_or("unstuck heading")?
            .edges()[1],
        top - 30.0
    );
    assert!(
        built.get() < 80,
        "{} calls for a 100k-row source",
        built.get()
    );
    Ok(())
}

#[test]
fn section_list_collapses_at_the_scroll_anchor_and_selects_a_local_index() -> TestResult {
    let graph = Reactive::default();
    let model = SectionList::new(
        &graph,
        vec![
            ListSection::new("a", "Alpha", FIRST),
            ListSection::new("b", "Beta", 100),
            ListSection::new("empty", "Empty group", 0),
        ],
    )?;
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut harness = Harness::new(
        PhysicalSize::new(240, 100),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let (model, events) = (model.clone(), Rc::clone(&events));
            move || {
                let (events, model) = (Rc::clone(&events), model.clone());
                Element::component(move |_| {
                    let events = Rc::clone(&events);
                    Ok(model
                        .view(
                            20.0,
                            true,
                            |group, row| format!("{group}/{row}"),
                            move |event| events.borrow_mut().push(event),
                        )?
                        .height(80.0))
                })
            }
        },
    )?;
    let header = harness.query()?.find_by_label("Alpha").ok_or("Alpha")?;
    assert!(harness.scroll(CURSOR, 10_000.0)?);
    assert!(harness.click(Point::new(50.0, 10.0))?);
    assert!(model.is_collapsed("a"));
    assert_eq!(harness.query()?.find_by_label("Alpha"), Some(header));
    assert_eq!(
        harness.query()?.role(
            harness
                .query()?
                .find_by_label("1/0")
                .ok_or("first Beta row")?
        ),
        Some(Role::ListItem)
    );
    assert!(harness.click(Point::new(50.0, 50.0))?);
    assert_eq!(model.selected(), Some(("b".into(), 0)));
    assert!(model.set_collapsed("b", true));
    assert!(!model.set_collapsed("empty", true));
    assert!(!model.set_collapsed("unknown", true));
    assert!(!model.set_selected(Some(("b", 100))));
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert!(query.find_by_label("1/0").is_none());
    assert_eq!(
        query.role(query.find_by_label("Empty group").ok_or("empty header")?),
        Some(Role::Group)
    );
    assert_eq!(model.selected(), Some(("b".into(), 0)));
    assert_eq!(
        *events.borrow(),
        [
            SectionListEvent::Toggle {
                section: "a".into(),
                collapsed: true
            },
            SectionListEvent::Select {
                section: "b".into(),
                index: 0
            },
        ]
    );
    assert!(model.set_selected(None));
    assert_eq!(model.selected(), None);
    Ok(())
}

#[test]
fn section_list_rejects_duplicates_overflow_and_invalid_heights() -> TestResult {
    let graph = Reactive::default();
    assert!(matches!(
        SectionList::new(
            &graph,
            vec![
                ListSection::new("same", "One", 1),
                ListSection::new("same", "Two", 0),
            ]
        ),
        Err(UiError::DuplicateKey(_))
    ));
    assert!(matches!(
        SectionList::new(&graph, vec![ListSection::new("huge", "Huge", usize::MAX)]),
        Err(UiError::VirtualDimensions { .. })
    ));
    let empty = SectionList::new(&graph, Vec::new())?;
    assert!(matches!(
        empty.view(f32::NAN, true, |_, _| "", |_| {}),
        Err(UiError::VirtualDimensions { .. })
    ));
    let built = Rc::new(Cell::new(0));
    let mut harness = Harness::new(
        PhysicalSize::new(200, 100),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let built = Rc::clone(&built);
            move || {
                let (empty, built) = (empty.clone(), Rc::clone(&built));
                Element::component(move |_| {
                    let built = Rc::clone(&built);
                    Ok(empty
                        .view(
                            20.0,
                            true,
                            move |_, _| {
                                built.set(built.get() + 1);
                                "Unexpected row"
                            },
                            |_| {},
                        )?
                        .height(80.0))
                })
            }
        },
    )?;
    let query = harness.query()?;
    assert!(query.find_by_role(Role::VirtualList).is_some());
    assert_eq!(query.all_nodes().len(), 2); // implicit view root and empty viewport
    assert!(!harness.scroll(CURSOR, 500.0)?);
    assert_eq!(built.get(), 0);
    Ok(())
}
