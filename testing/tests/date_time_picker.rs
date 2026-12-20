//! Exercises calendar selection and validation in the real retained/software widget.

use std::cell::Cell;
use std::rc::Rc;

use apex::components::widgets::{
    CalendarDate, DateTimeFormat, DateTimePickerModel, DateTimeValue, date_time_picker_view,
};
use apex::components::{Role, TextCommand, UiConfig};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn click(ui: &mut Harness, label: &str) -> TestResult<()> {
    let query = ui.query()?;
    let id = query
        .find_by_label(label)
        .ok_or_else(|| format!("missing {label}"))?;
    let [l, t, r, b] = query.bounds(id).ok_or("missing bounds")?.edges();
    assert!(ui.click(Point::new(f64::from(l + r) / 2.0, f64::from(t + b) / 2.0))?);
    Ok(())
}

#[test]
fn date_time_picker_selects_calendar_date_and_rejects_invalid_draft_in_view() -> TestResult<()> {
    let initial = DateTimeValue::new(CalendarDate::new(2024, 1, 30).ok_or("date")?, 23, 52, 0)
        .ok_or("time")?;
    let graph = Reactive::default();
    let state = graph.signal(
        DateTimePickerModel::new(initial, DateTimeFormat::Hour12, -330, 10).ok_or("config")?,
    );
    let last_commit = Rc::new(Cell::new(None));
    let mut ui = Harness::new(
        PhysicalSize::new(640, 480),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let (state, last_commit) = (state.clone(), Rc::clone(&last_commit));
            move || {
                date_time_picker_view(&state, "Meeting", &UiConfig::default(), {
                    let last_commit = Rc::clone(&last_commit);
                    move |value| last_commit.set(Some(value))
                })
            }
        },
    )?;
    let field = ui.query()?.find_by_label("Meeting").ok_or("spin field")?;
    assert_eq!(ui.query()?.role(field), Some(Role::SpinButton));
    for label in ["Choose date", "Next month", "29", "Later"] {
        click(&mut ui, label)?;
        assert_eq!(state.get().value(), initial);
        assert_eq!(last_commit.get(), None);
    }
    click(&mut ui, "Apply")?;
    let applied = last_commit.get().ok_or("committed selection")?;
    assert_eq!(applied.date().ymd(), (2024, 3, 1));
    assert_eq!(applied.hms(), (0, 2, 0));
    assert_eq!(state.get().value(), applied);
    click(&mut ui, "Meeting")?;
    ui.edit_text(TextCommand::SelectAll)?;
    ui.edit_text(TextCommand::Insert("2024-02-30 12:00:00 PM"))?;
    click(&mut ui, "Apply")?;
    let query = ui.query()?;
    let alert = query
        .find_by_label("Enter a valid date and time: YYYY-MM-DD HH:MM:SS AM/PM")
        .ok_or("validation feedback")?;
    assert_eq!(query.role(alert), Some(Role::Alert));
    assert_eq!(state.get().value(), applied);
    click(&mut ui, "Cancel")?;
    assert!(
        ui.query()?
            .find_by_label("Enter a valid date and time: YYYY-MM-DD HH:MM:SS AM/PM")
            .is_none()
    );
    assert_eq!(last_commit.get(), Some(applied));
    Ok(())
}
