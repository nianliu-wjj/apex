//! Guard outcomes, token cancellation, redirects, history boundaries, and restoration.
use apex::app::{GuardOutcome, NavNode, NavTarget, Navigator};

#[test]
fn history_truncates_forward_entries_and_back_runs_guards() {
    let mut nav = Navigator::new(
        vec![
            NavNode::new("/", "Home"),
            NavNode::new("/a", "A"),
            NavNode::new("/b", "B"),
        ],
        "/",
    );
    nav.add_guard(|_, _| GuardOutcome::Continue);
    assert_eq!(nav.navigate(NavTarget::new("/a")), GuardOutcome::Continue);
    assert_eq!(nav.back(), GuardOutcome::Continue);
    assert_eq!(nav.navigate(NavTarget::new("/b")), GuardOutcome::Continue);
    assert_eq!(nav.history().len(), 2);
    assert!(matches!(nav.forward(), GuardOutcome::Abort(_)));
    nav.add_guard(|_, _| GuardOutcome::Superseded);
    assert_eq!(nav.back(), GuardOutcome::Superseded);
    assert_eq!(nav.current().path(), "/b");
}

#[test]
fn route_tree_navigation_tokens_and_history_boundaries() {
    let node = NavNode::new("/", "Home").with_child(NavNode::new("/child", "Child"));
    assert_eq!(
        (node.path(), node.title(), node.children().len()),
        ("/", "Home", 1)
    );
    let mut nav = Navigator::new(vec![node], "/");
    assert!(matches!(nav.back(), GuardOutcome::Abort(_)));
    assert!(matches!(nav.forward(), GuardOutcome::Abort(_)));
    assert!(matches!(
        nav.navigate(NavTarget::new("missing")),
        GuardOutcome::Abort(_)
    ));
    let old = nav.begin_navigation();
    let current = nav.begin_navigation();
    assert_eq!(
        nav.navigate_with_token(old, NavTarget::new("/child")),
        GuardOutcome::Superseded
    );
    let target = NavTarget::new("/child").with_param("id", "7");
    assert_eq!(target.path(), "/child");
    assert_eq!(target.params().get("id").map(String::as_str), Some("7"));
    assert_eq!(
        nav.navigate_with_token(current, target),
        GuardOutcome::Continue
    );
    assert_eq!(nav.current().title(), "Child");
    assert_eq!(
        nav.current().params().get("id").map(String::as_str),
        Some("7")
    );
    assert_eq!(nav.back(), GuardOutcome::Continue);
    assert_eq!(nav.forward(), GuardOutcome::Continue);
    nav.restore_routes(&["missing".into()]);
    assert_eq!(nav.history().len(), 2);
    nav.restore_routes(&["/".into()]);
    assert_eq!(nav.current().path(), "/");
    nav.add_guard(|_, _| GuardOutcome::Abort("unsaved".into()));
    assert_eq!(
        nav.navigate(NavTarget::new("/child")),
        GuardOutcome::Abort("unsaved".into())
    );
    let mut looping = Navigator::new(vec![NavNode::new("/", "Home")], "/");
    looping.add_guard(|_, _| GuardOutcome::Redirect(NavTarget::new("/")));
    assert!(
        matches!(looping.navigate(NavTarget::new("/")), GuardOutcome::Abort(message) if message.contains("8 hops"))
    );
}

#[test]
fn ranked_route_resolution_is_pure_and_preserves_nested_matches() -> Result<(), &'static str> {
    let mut nav = Navigator::new(
        vec![
            NavNode::new("/projects/*rest", "Other"),
            NavNode::new("/projects", "Projects")
                .with_child(NavNode::new(":id", "Project").with_child(NavNode::new("edit", "Edit")))
                .with_child(NavNode::new("new", "New")),
            NavNode::new("/", "Home"),
        ],
        "/",
    );
    nav.add_guard(|_, target| {
        if target.path().ends_with("/edit") && target.params()["id"] != "apex" {
            return GuardOutcome::Abort("expected path capture".into());
        }
        GuardOutcome::Continue
    });
    let target = NavTarget::new("/projects/apex/edit")
        .with_param("id", "not-the-path")
        .with_param("from", "search");
    let snapshot = nav.resolve(&target).ok_or("expected nested route")?;
    assert_eq!(snapshot.title(), "Edit");
    assert_eq!(
        snapshot.matched(),
        ["/projects", "/projects/:id", "/projects/:id/edit"]
    );
    assert_eq!(snapshot.params()["id"], "apex");
    assert_eq!(snapshot.params()["from"], "search");
    assert_eq!(nav.current().path(), "/");
    assert_eq!(nav.history().len(), 1);
    assert_eq!(nav.navigate(target), GuardOutcome::Continue);
    assert_eq!(nav.current(), &snapshot);

    for (path, title, rest) in [
        ("/projects/new", "New", None),
        ("/projects", "Projects", None),
        ("/projects/a/b", "Other", Some("a/b")),
    ] {
        let snapshot = nav
            .resolve(&NavTarget::new(path))
            .ok_or("expected ranked match")?;
        assert_eq!(snapshot.title(), title);
        assert_eq!(snapshot.params().get("rest").map(String::as_str), rest);
    }
    assert!(nav.resolve(&NavTarget::new("/project/new")).is_none());
    assert!(nav.resolve(&NavTarget::new("projects/new")).is_none());
    nav.restore_routes(&["/missing".into(), "/projects/restored/edit".into()]);
    assert_eq!(nav.history().len(), 1);
    assert_eq!(nav.current().params()["id"], "restored");

    let initialized = Navigator::new(vec![NavNode::new("/view/:id", "View")], "/view/42");
    assert_eq!(initialized.current().params()["id"], "42");
    assert!(initialized.resolve(&NavTarget::new("/view/")).is_none());
    Ok(())
}
