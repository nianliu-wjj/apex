//! 路由记录级守卫：`before_enter` / `before_leave` 的 Allow / Abort / Redirect。

use std::cell::Cell;
use std::rc::Rc;

use apex::app::{RouteRecord, RouterV2, RouterV2GuardOutcome};

#[test]
fn before_enter_abort_blocks_navigation() -> Result<(), Box<dyn std::error::Error>> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/admin", "Admin").with_before_enter(|_, _, _| {
                RouterV2GuardOutcome::Abort("not signed in".to_owned())
            }),
        ],
        "/",
    );
    assert!(
        router.navigate("/admin").is_err(),
        "abort must block navigation"
    );
    // 仍在首页。
    assert_eq!(router.current().path(), "/");
    Ok(())
}

#[test]
fn before_enter_allow_permits_navigation() -> Result<(), Box<dyn std::error::Error>> {
    let calls = Rc::new(Cell::new(0_u32));
    let counter = Rc::clone(&calls);
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/admin", "Admin").with_before_enter(move |_, _, _| {
                counter.set(counter.get() + 1);
                RouterV2GuardOutcome::Allow
            }),
        ],
        "/",
    );
    router.navigate("/admin")?;
    assert_eq!(router.current().path(), "/admin");
    assert_eq!(calls.get(), 1, "enter guard must run exactly once");
    Ok(())
}

#[test]
fn before_enter_redirect_sends_navigation_elsewhere() -> Result<(), Box<dyn std::error::Error>> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/login", "Login"),
            RouteRecord::new("/admin", "Admin")
                .with_before_enter(|_, _, _| RouterV2GuardOutcome::Redirect("/login".to_owned())),
        ],
        "/",
    );
    router.navigate("/admin")?;
    assert_eq!(
        router.current().path(),
        "/login",
        "redirect must land on the target route"
    );
    Ok(())
}

#[test]
fn before_leave_runs_when_leaving_the_record() -> Result<(), Box<dyn std::error::Error>> {
    let leaving = Rc::new(Cell::new(false));
    let flag = Rc::clone(&leaving);
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/editor", "Editor").with_before_leave(move |_, _, _| {
                flag.set(true);
                RouterV2GuardOutcome::Allow
            }),
        ],
        "/",
    );
    router.navigate("/editor")?;
    assert!(!leaving.get(), "leave guard must not run on entry");
    router.navigate("/")?;
    assert!(leaving.get(), "leave guard must run when leaving");
    Ok(())
}

#[test]
fn before_leave_abort_keeps_the_current_route() -> Result<(), Box<dyn std::error::Error>> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/editor", "Editor").with_before_leave(|_, _, _| {
                RouterV2GuardOutcome::Abort("unsaved changes".to_owned())
            }),
        ],
        "/",
    );
    router.navigate("/editor")?;
    assert!(
        router.navigate("/").is_err(),
        "leave abort must block navigation"
    );
    assert_eq!(
        router.current().path(),
        "/editor",
        "aborted leave must keep the current route"
    );
    Ok(())
}

#[test]
fn nested_records_run_enter_guards_root_to_leaf() -> Result<(), Box<dyn std::error::Error>> {
    let order = Rc::new(std::cell::RefCell::new(Vec::new()));
    let a = Rc::clone(&order);
    let b = Rc::clone(&order);
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/account", "Account")
                .with_name("account")
                .with_before_enter(move |_, path, _| {
                    a.borrow_mut().push(format!("account:{path}"));
                    RouterV2GuardOutcome::Allow
                }),
        ],
        "/",
    );
    router.add_child_route(
        "account",
        RouteRecord::new("settings", "Settings").with_before_enter(move |_, path, _| {
            b.borrow_mut().push(format!("settings:{path}"));
            RouterV2GuardOutcome::Allow
        }),
    )?;
    router.navigate("/account/settings")?;
    assert_eq!(
        order.borrow().as_slice(),
        ["account:/account/settings", "settings:/account/settings"],
        "enter guards must run root-to-leaf"
    );
    Ok(())
}
