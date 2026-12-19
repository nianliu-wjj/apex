//! Behavioral checks for the mounted search control, software raster, and controlled state.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use apex::components::widgets::{SearchBoxEvent, SearchBoxModel, search_box_view};
use apex::components::{Role, TextCommand, UiConfig};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

#[test]
fn search_box_renders_placeholder_and_selects_and_clears_via_pointer()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let state = graph.signal(SearchBoxModel::default());
    let hint = graph.signal("Try a file name");
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut ui = Harness::new(
        PhysicalSize::new(480, 280),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let (state, hint, events) = (state.clone(), hint.clone(), Rc::clone(&events));
            move || {
                let events = Rc::clone(&events);
                search_box_view(
                    &state,
                    "Find files",
                    hint.get(),
                    &UiConfig::default(),
                    move |event| {
                        events.borrow_mut().push(event);
                    },
                )
            }
        },
    )?;
    let point = |ui: &Harness, name| -> Result<Point, Box<dyn std::error::Error>> {
        let query = ui.query()?;
        let id = query.find_by_label(name).ok_or("missing control")?;
        let [l, t, r, b] = query.bounds(id).ok_or("missing bounds")?.edges();
        Ok(Point::new(
            f64::from((l + r) / 2.0),
            f64::from((t + b) / 2.0),
        ))
    };
    assert!(ui.query()?.find_by_role(Role::SearchInput).is_some());
    assert!(ui.query()?.find_by_label("Enter a search query").is_some());
    let placeholder_frame = ui.pixels().to_vec();
    hint.set("");
    assert!(ui.run_frame()?);
    assert_ne!(ui.pixels(), placeholder_frame);
    hint.set("Try a file name");
    assert!(ui.run_frame()?);
    assert_eq!(ui.pixels(), placeholder_frame);
    ui.click(point(&ui, "Clear search")?)?;
    assert!(
        events.borrow().is_empty(),
        "empty clear must not emit an event"
    );
    ui.click(point(&ui, "Find files")?)?;
    ui.edit_text(TextCommand::Insert("  ap "))?;
    let revision = state.get().revision();
    assert_eq!(
        events.borrow().as_slice(),
        [SearchBoxEvent::Suggest {
            query: Rc::from("ap"),
            revision
        }]
    );
    state.update(|model| assert!(model.set_loading(revision, true)));
    ui.advance(Duration::from_millis(50));
    ui.run_frame()?;
    assert!(ui.query()?.find_by_label("Searching…").is_some());
    ui.edit_text(TextCommand::Submit)?;
    assert_eq!(events.borrow().len(), 1, "loading blocks submission");
    state.update(|model| assert!(model.set_suggestions(revision, ["apex.rs", "app.rs"])));
    ui.run_frame()?;
    assert!(
        ui.query()?
            .find_by_label("Suggestions available: 2")
            .is_some()
    );
    ui.click(point(&ui, "app.rs")?)?;
    assert_eq!(state.get().query(), "app.rs");
    assert!(
        ui.query()?.find_by_label("app.rs").is_none(),
        "selection closes results"
    );
    assert_eq!(
        events.borrow().last(),
        Some(&SearchBoxEvent::Submit {
            query: Rc::from("app.rs"),
            revision: state.get().revision(),
        })
    );
    ui.click(point(&ui, "Clear search")?)?;
    assert!(state.get().query().is_empty());
    assert_eq!(events.borrow().last(), Some(&SearchBoxEvent::Clear));
    let revision = state.get().revision();
    state.update(|model| assert!(!model.set_suggestions(revision, ["must not reappear"])));
    assert!(ui.query()?.find_by_label("Enter a search query").is_some());
    assert_eq!(events.borrow().len(), 3);
    assert!(!ui.run_frame()?);
    Ok(())
}

#[test]
fn search_box_model_rejects_aba_results_invalid_input_and_unbounded_lists()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let state = graph.signal(SearchBoxModel::default());
    state.update(|model| {
        assert!(!model.set_query("unsupported\nquery"));
        assert!(!model.set_query("x".repeat(1_000_000)));
        assert!(model.set_query("abc"));
        let original = model.revision();
        assert!(!model.set_query("abc"));
        assert!(model.set_query("def"));
        assert!(model.set_query("abc"));
        assert!(!model.set_loading(original, true));
        assert!(!model.set_suggestions(original, ["stale"]));
        let response = [
            "",
            "line\nseparator",
            "c",
            "d",
            "e",
            "f",
            "g",
            "h",
            "overflow",
        ];
        assert!(model.set_suggestions(model.revision(), response));
    });
    let ui = Harness::new(
        PhysicalSize::new(480, 480),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        move || search_box_view(&state, "Find", "Search", &UiConfig::default(), |_| {}),
    )?;
    let query = ui.query()?;
    assert!(query.find_by_label("Suggestions available: 6").is_some());
    for excluded in ["stale", "line\nseparator", "overflow", "Searching…"] {
        assert!(query.find_by_label(excluded).is_none());
    }
    Ok(())
}
