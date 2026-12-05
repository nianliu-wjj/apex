//! Guard outcomes, token cancellation, redirects, history boundaries, and restoration.
use apex_app::{GuardOutcome, NavNode, NavTarget, Navigator};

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
