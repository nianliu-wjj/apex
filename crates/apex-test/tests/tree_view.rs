//! Headless TreeView selection, disclosure and deferred-load lifecycle.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use apex::components::{Element, Role, TreeEntry, TreeView, TreeViewEvent, UiError};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn mount(
    graph: Reactive,
    model: &TreeView,
    events: &Rc<RefCell<Vec<TreeViewEvent>>>,
) -> TestResult<Harness> {
    let (model, events) = (model.clone(), Rc::clone(events));
    Ok(Harness::new(
        PhysicalSize::new(240, 120),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        move || {
            let (model, events) = (model.clone(), Rc::clone(&events));
            Element::component(move |_| {
                let events = Rc::clone(&events);
                Ok(model
                    .view("Files", 24.0, move |event| events.borrow_mut().push(event))?
                    .height(120.0))
            })
        },
    )?)
}

#[test]
fn tree_view_pointer_multiselect_survives_collapse_and_keyed_reorder() -> TestResult {
    let group = TreeEntry::new("root", "Folder", 0);
    let child = TreeEntry::new("child", "Record", 1);
    let peer = TreeEntry::new("other", "Other", 0);
    let graph = Reactive::default();
    let model = TreeView::new(
        &graph,
        vec![group.clone(), child.clone(), peer.clone()],
        true,
    )?;
    let mut harness = mount(graph, &model, &Rc::default())?;
    let query = harness.query()?;
    let root = query.find_by_label("Files").ok_or("tree")?;
    let folder = query.find_by_label("Folder").ok_or("branch")?;
    assert_eq!(query.role(root), Some(Role::VirtualTree));
    assert_eq!(query.role(folder), Some(Role::TreeItem));
    assert!(query.find_by_label("Record").is_none());
    assert!(harness.click(Point::new(50.0, 10.0))?);
    assert!(model.is_selected("root") && model.is_expanded("root"));
    assert!(harness.click(Point::new(50.0, 32.0))?);
    assert!(model.is_selected("root") && model.is_selected("child"));
    assert!(harness.click(Point::new(50.0, 10.0))?);
    assert!(!model.is_selected("root") && !model.is_expanded("root"));
    assert!(model.is_selected("child"));
    assert!(harness.query()?.find_by_label("Record").is_none());
    assert!(harness.click(Point::new(50.0, 10.0))?);
    model.replace_entries(vec![peer.clone(), group, child])?;
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("Folder"), Some(folder));
    assert!(model.is_selected("child") && model.is_expanded("root"));
    model.replace_entries(vec![peer])?;
    assert!(!model.is_selected("root") && !model.is_selected("child"));
    assert!(!model.set_selected("unknown", true));
    Ok(())
}

fn take_load(events: &Rc<RefCell<Vec<TreeViewEvent>>>, key: &str) -> TestResult<u64> {
    let mut events = events.borrow_mut();
    let event = events.pop().ok_or("missing deferred request")?;
    assert!(events.is_empty());
    match event {
        TreeViewEvent::Load {
            key: found,
            request,
        } if key == found.as_ref() => Ok(request),
        _ => Err("unexpected deferred request".into()),
    }
}

#[test]
fn tree_view_deferred_children_reject_stale_and_invalid_responses() -> TestResult {
    let deferred = TreeEntry::new("remote", "Remote", 0).with_lazy_children();
    let other = TreeEntry::new("peer", "Peer", 0).with_lazy_children();
    let graph = Reactive::default();
    let model = TreeView::new(&graph, vec![deferred.clone(), other.clone()], false)?;
    let events = Rc::default();
    let mut harness = mount(graph, &model, &events)?;
    let remote = Point::new(50.0, 10.0);
    let peer = Point::new(50.0, 32.0);
    assert!(harness.click(remote)?);
    let canceled = take_load(&events, "remote")?;
    assert!(model.is_expanded("remote"));
    assert!(harness.click(remote)?);
    assert!(!model.complete_load("remote", canceled, Some(Vec::new()))?);
    assert!(harness.click(remote)?);
    let replaced = take_load(&events, "remote")?;
    model.replace_entries(vec![deferred, other])?;
    assert!(harness.run_frame()?);
    assert!(!model.complete_load("remote", replaced, None)?);
    assert!(!model.is_expanded("remote"));
    assert!(harness.click(remote)?);
    let active = take_load(&events, "remote")?;
    assert!(harness.click(peer)?);
    let peer_request = take_load(&events, "peer")?;
    assert!(model.is_selected("peer") && !model.is_selected("remote"));

    harness.advance(Duration::from_millis(75));
    assert!(harness.query()?.find_by_label("Child").is_none());
    assert!(matches!(
        model.complete_load(
            "remote",
            active,
            Some(vec![TreeEntry::new("peer", "Duplicate", 0)])
        ),
        Err(UiError::DuplicateKey(_))
    ));
    assert!(matches!(
        model.complete_load(
            "remote",
            active,
            Some(vec![TreeEntry::new("child", "Bad depth", 1)])
        ),
        Err(UiError::TreeLevel { .. })
    ));
    assert!(model.complete_load(
        "remote",
        active,
        Some(vec![TreeEntry::new("child", "Child", 0)])
    )?);
    assert!(harness.run_frame()?);
    assert!(harness.query()?.find_by_label("Child").is_some());
    assert!(model.is_expanded("remote"));
    assert!(!model.complete_load("remote", active, None)?);

    assert!(model.complete_load("peer", peer_request, None)?);
    assert!(harness.run_frame()?);
    assert!(!model.is_expanded("peer"));
    let relocated = Point::new(50.0, 59.0);
    assert!(harness.click(relocated)?);
    assert!(model.complete_load("peer", take_load(&events, "peer")?, Some(Vec::new()))?);
    assert!(harness.run_frame()?);
    assert!(harness.click(relocated)?);
    assert!(!model.is_expanded("peer"));
    assert!(events.borrow().is_empty());
    assert!(matches!(
        model.view("Invalid", 0.0, |_| {}),
        Err(UiError::VirtualDimensions { .. })
    ));
    Ok(())
}
