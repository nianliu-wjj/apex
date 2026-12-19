//! Native-independent software projection and scroll input for the log.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use apex::components::{Element, Log, LogEntry, LogEvent, LogLevel, Role, UiError};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::{Harness, HarnessError};

const LOG: Point = Point::new(60.0, 36.0);
type TestResult = Result<(), Box<dyn std::error::Error>>;

fn mount(graph: Reactive, log: Log) -> Result<Harness, HarnessError> {
    Harness::new(
        PhysicalSize::new(280, 100),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        move || {
            let log = log.clone();
            Element::component(move |_| Ok(log.view(20.0)?.height(100.0)))
        },
    )
}

#[test]
fn log_batches_high_frequency_appends_with_bounded_retention_and_mounted_rows() -> TestResult {
    let graph = Reactive::default();
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = Log::new(&graph, 32_000).on_event({
        let events = Rc::clone(&events);
        move |event| events.borrow_mut().push(event)
    });
    let mut harness = mount(graph, log.clone())?;
    log.extend((0..100_000).map(|i| LogEntry::new(LogLevel::Info, format!("record {i}"))));
    harness.advance(Duration::from_millis(16));
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert!(query.find_by_role(Role::Scroll).is_some());
    assert!(query.find_by_label("Info: record 99999").is_some());
    assert!(query.find_by_label("Info: record 68000").is_none());
    assert!(query.all_nodes().len() < 32);
    assert!(harness.scroll(LOG, -1_000_000.0)?);
    let query = harness.query()?;
    assert!(query.find_by_label("Info: record 67999").is_none());
    assert!(query.find_by_label("Info: record 68000").is_some());
    assert!(query.all_nodes().len() < 32);

    log.set_min_level(LogLevel::Warn);
    harness.run_frame()?;
    assert!(harness.query()?.find_by_role(Role::ListItem).is_none());
    assert!(!harness.scroll(LOG, 500.0)?);
    log.append(LogLevel::Warn, "retained warning");
    harness.run_frame()?;
    assert!(
        harness
            .query()?
            .find_by_label("Warn: retained warning")
            .is_some()
    );
    log.set_min_level(LogLevel::Trace);
    harness.run_frame()?;
    harness.scroll(LOG, -1_000_000.0)?;
    let query = harness.query()?;
    assert!(query.find_by_label("Info: record 68000").is_none());
    assert!(query.find_by_label("Info: record 68001").is_some());
    log.clear();
    harness.run_frame()?;
    assert!(harness.query()?.find_by_role(Role::ListItem).is_none());
    assert_eq!(
        *events.borrow(),
        [
            LogEvent::Append(100_000),
            LogEvent::Filter(LogLevel::Warn),
            LogEvent::Append(1),
            LogEvent::Filter(LogLevel::Trace),
            LogEvent::Clear
        ]
    );
    Ok(())
}

#[test]
fn log_follows_only_matching_appends_when_enabled() -> TestResult {
    let graph = Reactive::default();
    let log = Log::new(&graph, 100);
    log.extend((0..40).map(|i| LogEntry::new(LogLevel::Info, i.to_string())));
    let mut harness = mount(graph, log.clone())?;
    assert!(harness.query()?.find_by_label("Info: 39").is_some());
    assert!(harness.scroll(LOG, -1600.0)?);
    log.set_min_level(LogLevel::Info);
    log.append(LogLevel::Debug, "filtered");
    harness.run_frame()?;
    assert!(harness.query()?.find_by_label("Info: 0").is_some());
    log.append(LogLevel::Info, "follows");
    harness.run_frame()?;
    assert!(harness.query()?.find_by_label("Info: follows").is_some());
    log.set_auto_scroll(false);
    harness.run_frame()?;
    assert!(harness.scroll(LOG, -1600.0)?);
    log.append(LogLevel::Info, "paused");
    harness.run_frame()?;
    assert!(harness.query()?.find_by_label("Info: 0").is_some());
    assert!(harness.query()?.find_by_label("Info: paused").is_none());
    log.set_auto_scroll(true);
    harness.run_frame()?;
    assert!(harness.query()?.find_by_label("Info: paused").is_some());
    Ok(())
}

#[test]
fn log_zero_capacity_and_invalid_row_height_are_safe() -> TestResult {
    let graph = Reactive::default();
    let events = Rc::new(Cell::new(0));
    let log = Log::new(&graph, 0).on_event({
        let events = Rc::clone(&events);
        move |_| events.set(events.get() + 1)
    });
    log.append(LogLevel::Error, "never recorded");
    assert_eq!(events.get(), 0);
    assert!(matches!(
        log.view(f32::NAN),
        Err(UiError::VirtualDimensions { .. })
    ));
    let harness = mount(graph, log)?;
    let query = harness.query()?;
    assert!(query.find_by_role(Role::ListItem).is_none());
    assert!(query.find_by_label("Error #1: never recorded").is_none());
    Ok(())
}
