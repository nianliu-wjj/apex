//! Startup flag integration exercised against a rendered, retained window.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use anyhow::Context as _;
use apex::app::StartupFlags;
use apex::components::widgets::{SplashEvent, SplashScreen};
use apex::components::{Element, Role, UiConfig};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::{Clock as _, ViewObserver as _};
use apex_test::Harness;

type LastEvent = Rc<Cell<Option<SplashEvent>>>;

fn fixture(skippable: bool) -> anyhow::Result<(Harness, SplashScreen, LastEvent)> {
    let graph = Reactive::default();
    let events = Rc::new(Cell::new(None));
    let splash = SplashScreen::new(&graph, "Apex Editor", "Restoring workspace", skippable, {
        let events = events.clone();
        move |event| assert!(events.replace(Some(event)).is_none())
    });
    let harness = Harness::new(
        PhysicalSize::new(320, 210),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let splash = splash.clone();
            move || {
                splash.view(
                    Element::column([Element::button("Open", || {}).width(80.0).height(28.0)]),
                    &UiConfig::default(),
                )
            }
        },
    )?;
    Ok((harness, splash, events))
}

#[test]
fn splash_pointer_skips_only_through_the_visible_action() -> anyhow::Result<()> {
    let (mut harness, splash, events) = fixture(true)?;
    let query = harness.query()?;
    let dialog = query.find_by_role(Role::Dialog).context("dialog")?;
    let content = query.find_by_label("Open").context("content")?;
    let size = query.bounds(dialog).context("dialog bounds")?;
    assert_eq!(size.edges(), [0.0, 0.0, 320.0, 210.0]);
    assert_eq!(query.find_by_label("Apex Editor"), Some(dialog));
    assert!(query.find_by_label("Restoring workspace").is_some());
    let behind = Point::new(10.0, 10.0);
    assert_ne!(query.hit_test(behind), Some(content));
    harness.click(behind)?;
    assert!(events.get().is_none());
    splash.set_progress(0.5);
    harness.run_frame()?;
    let query = harness.query()?;
    assert_eq!(
        query.find_by_label("Loading 50%"),
        query.find_by_role(Role::ProgressBar)
    );
    let skip = query.find_by_label("Skip").context("skip action")?;
    let [left, top, right, bottom] = query.bounds(skip).context("skip bounds")?.edges();
    harness.click(Point::new(
        f64::from(left + right) / 2.0,
        f64::from(top + bottom) / 2.0,
    ))?;
    assert_eq!(events.get(), Some(SplashEvent::Skip));
    let query = harness.query()?;
    assert!(query.find_by_role(Role::Dialog).is_none());
    assert_eq!(query.find_by_label("Open"), Some(content));
    assert_eq!(query.hit_test(behind), Some(content));
    assert!(!splash.finish());
    let start = harness.clock().now();
    let mut observer = StartupFlags::default().splash_observer(splash, start);
    assert_eq!(observer.next_frame_deadline(start), None);
    assert!(!observer.on_frame(start + Duration::from_secs(3)));
    Ok(())
}

#[test]
fn splash_reveal_budget_releases_even_unskippable_content_exactly_once() -> anyhow::Result<()> {
    let (mut harness, splash, events) = fixture(false)?;
    let start = harness.clock().now();
    let flags =
        StartupFlags::from_lookup(|key| (key == "APEX_REVEAL_BUDGET_MS").then(|| "25".into()));
    let mut observer = flags.splash_observer(splash.clone(), start);
    let deadline = start + Duration::from_millis(25);
    assert_eq!(observer.next_frame_deadline(start), Some(deadline));
    assert!(harness.query()?.find_by_label("Skip").is_none());
    splash.set_progress(0.25);
    harness.advance(Duration::from_millis(24));
    assert!(!observer.on_frame(harness.clock().now()));
    assert!(events.get().is_none());
    harness.run_frame()?;
    assert!(harness.query()?.find_by_role(Role::Dialog).is_some());
    harness.advance(Duration::from_millis(1));
    assert!(observer.on_frame(harness.clock().now()));
    assert_eq!(observer.next_frame_deadline(deadline), None);
    assert!(!observer.on_frame(deadline));
    assert_eq!(events.get(), Some(SplashEvent::Finish));
    assert!(harness.run_frame()?);
    assert!(harness.query()?.find_by_role(Role::Dialog).is_none());
    assert!(!harness.run_frame()?);
    assert_eq!(splash.progress(), None);
    Ok(())
}
