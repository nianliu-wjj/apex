use std::rc::Rc;

use apex::reactive::Signal;

use super::inputs::{CalendarDate, CalendarModel, calendar_view, days_in_month};
use crate::components::{Element, Role, TextCommand, UiConfig};

const SECONDS_PER_DAY: i32 = 86_400;

/// Clock presentation and input format for a date/time picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeFormat {
    /// `YYYY-MM-DD HH:MM:SS` from 00:00:00 to 23:59:59.
    Hour24,
    /// `YYYY-MM-DD HH:MM:SS AM/PM` from 12:00:00 AM to 11:59:59 PM.
    Hour12,
}

impl DateTimeFormat {
    const fn pattern(self) -> &'static str {
        match self {
            Self::Hour24 => "YYYY-MM-DD HH:MM:SS",
            Self::Hour12 => "YYYY-MM-DD HH:MM:SS AM/PM",
        }
    }
}

/// A validated Gregorian date and civil time, without an implicit time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTimeValue {
    date: CalendarDate,
    seconds: i32,
}

impl DateTimeValue {
    /// Constructs a value, rejecting invalid hours, minutes and seconds.
    #[must_use]
    pub const fn new(date: CalendarDate, hour: u8, minute: u8, second: u8) -> Option<Self> {
        if hour >= 24 || minute >= 60 || second >= 60 {
            return None;
        }
        Some(Self {
            date,
            seconds: hour as i32 * 3600 + minute as i32 * 60 + second as i32,
        })
    }

    /// The Gregorian date.
    #[must_use]
    pub const fn date(self) -> CalendarDate {
        self.date
    }

    /// The 24-hour `(hour, minute, second)` tuple.
    #[must_use]
    pub fn hms(self) -> (u8, u8, u8) {
        (
            (self.seconds / 3600) as u8,
            (self.seconds / 60 % 60) as u8,
            (self.seconds % 60) as u8,
        )
    }

    fn shifted(self, delta_seconds: i32) -> Option<Self> {
        let seconds = self.seconds + delta_seconds;
        let (year, month, day) = self.date.ymd();
        let date = match seconds.div_euclid(SECONDS_PER_DAY) {
            -1 if day > 1 => CalendarDate::new(year, month, day - 1)?,
            -1 => {
                let (year, month) = if month == 1 {
                    (year - 1, 12)
                } else {
                    (year, month - 1)
                };
                CalendarDate::new(year, month, days_in_month(year, month))?
            }
            0 => self.date,
            1 if day < days_in_month(year, month) => CalendarDate::new(year, month, day + 1)?,
            1 if month < 12 => CalendarDate::new(year, month + 1, 1)?,
            1 => CalendarDate::new(year + 1, 1, 1)?,
            _ => return None,
        };
        Some(Self {
            date,
            seconds: seconds.rem_euclid(SECONDS_PER_DAY),
        })
    }

    fn format(self, format: DateTimeFormat) -> Rc<str> {
        let (hour, minute, second) = self.hms();
        let date = self.date.to_iso();
        match format {
            DateTimeFormat::Hour24 => format!("{date} {hour:02}:{minute:02}:{second:02}"),
            DateTimeFormat::Hour12 => {
                let meridiem = if hour < 12 { "AM" } else { "PM" };
                let hour = (hour + 11) % 12 + 1;
                format!("{date} {hour:02}:{minute:02}:{second:02} {meridiem}")
            }
        }
        .into()
    }

    fn parse(text: &str, format: DateTimeFormat) -> Option<Self> {
        fn number<T: std::str::FromStr>(text: &str, width: usize) -> Option<T> {
            (text.len() == width && text.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| text.parse().ok())?
        }
        let mut parts = text.split(' ');
        let mut date = parts.next()?.split('-');
        let mut time = parts.next()?.split(':');
        let date_value = CalendarDate::new(
            number(date.next()?, 4)?,
            number(date.next()?, 2)?,
            number(date.next()?, 2)?,
        )?;
        let hour: u8 = number(time.next()?, 2)?;
        let minute = number(time.next()?, 2)?;
        let second = number(time.next()?, 2)?;
        let hour = match format {
            DateTimeFormat::Hour24 => hour,
            DateTimeFormat::Hour12 if (1..=12).contains(&hour) => {
                hour % 12
                    + match parts.next()? {
                        "AM" => 0,
                        "PM" => 12,
                        _ => return None,
                    }
            }
            DateTimeFormat::Hour12 => return None,
        };
        (date.next().is_none() && time.next().is_none() && parts.next().is_none())
            .then(|| Self::new(date_value, hour, minute, second))?
    }
}

/// Committed date/time, editable draft and calendar selection for `DateTimePicker`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateTimePickerModel {
    value: DateTimeValue,
    draft: Rc<str>,
    format: DateTimeFormat,
    offset_minutes: i16,
    step_minutes: u16,
    calendar: Option<CalendarModel>,
    invalid: bool,
}

impl DateTimePickerModel {
    /// `value` is local in the supplied fixed UTC offset. Rejects offsets outside +/-14 hours
    /// and steps outside 1..=1440 minutes.
    // shortcut: no regional/DST rules for fixed offsets; accept a zone database when named zones are needed.
    #[must_use]
    pub fn new(
        value: DateTimeValue,
        format: DateTimeFormat,
        offset_minutes: i16,
        step_minutes: u16,
    ) -> Option<Self> {
        ((-840..=840).contains(&offset_minutes) && (1..=1440).contains(&step_minutes)).then(|| {
            Self {
                value,
                draft: value.format(format),
                format,
                offset_minutes,
                step_minutes,
                calendar: None,
                invalid: false,
            }
        })
    }

    /// Committed local date and time.
    #[must_use]
    pub const fn value(&self) -> DateTimeValue {
        self.value
    }

    /// The committed time normalized to UTC, or `None` outside calendar years 1..=9999.
    #[must_use]
    pub fn utc_value(&self) -> Option<DateTimeValue> {
        self.value.shifted(-i32::from(self.offset_minutes) * 60)
    }

    /// Replaces the committed value from the owner, discarding uncommitted input.
    pub fn set_value(&mut self, value: DateTimeValue) {
        self.value = value;
        self.cancel();
    }

    fn set_draft(&mut self, draft: impl Into<Rc<str>>) {
        self.draft = draft.into();
        self.invalid = false;
    }

    fn parse_draft(&mut self) -> Option<DateTimeValue> {
        let value = DateTimeValue::parse(&self.draft, self.format);
        self.invalid = value.is_none();
        value
    }

    fn commit(&mut self) -> Option<DateTimeValue> {
        let value = self.parse_draft()?;
        self.set_value(value);
        Some(value)
    }

    fn cancel(&mut self) {
        self.set_draft(self.value.format(self.format));
        self.calendar = None;
    }

    fn spin(&mut self, command: TextCommand<'_>) {
        let next = match command {
            TextCommand::SpinCancel => return self.cancel(),
            TextCommand::SpinStep { backward } => {
                let step = i32::from(self.step_minutes) * 60;
                self.parse_draft()
                    .and_then(|value| value.shifted(if backward { -step } else { step }))
            }
            TextCommand::SpinBoundary { end } => self.parse_draft().map(|value| DateTimeValue {
                seconds: if end { SECONDS_PER_DAY - 1 } else { 0 },
                ..value
            }),
            _ => return,
        };
        if let Some(next) = next {
            self.set_draft(next.format(self.format));
            if self.calendar.is_some() {
                self.calendar = Some(calendar_for(next.date));
            }
        }
    }

    fn description(&self) -> String {
        let sign = if self.offset_minutes < 0 { '-' } else { '+' };
        let offset = self.offset_minutes.unsigned_abs();
        format!(
            "{} (UTC{sign}{:02}:{:02})",
            self.format.pattern(),
            offset / 60,
            offset % 60
        )
    }
}

fn calendar_for(date: CalendarDate) -> CalendarModel {
    let (year, month, _) = date.ymd();
    CalendarModel::new(year, month, Some(date))
}

fn change(
    state: &Signal<DateTimePickerModel>,
    action: impl FnOnce(&mut DateTimePickerModel),
) -> bool {
    let mut model = state.get();
    let before = model.clone();
    action(&mut model);
    if model == before {
        return false;
    }
    state.set(model);
    true
}

/// A named date/time field, calendar, step buttons and explicit Apply/Cancel controls.
/// Up/Down edit the draft; Home/End go to the first/last time of its day. Enter or Apply
/// commits a valid draft, and Escape or Cancel restores the committed value.
/// `on_commit` receives the committed local value, including when the same value is applied.
pub fn date_time_picker_view(
    state: &Signal<DateTimePickerModel>,
    label: &str,
    config: &UiConfig,
    on_commit: impl Fn(DateTimeValue) + 'static,
) -> Element {
    let model = state.get();
    let commit = {
        let state = state.clone();
        let on_commit = Rc::new(on_commit);
        move || {
            let mut value = None;
            change(&state, |model| value = model.commit());
            if let Some(value) = value {
                on_commit(value);
            }
        }
    };
    let mut input = Element::text_input(label, Rc::clone(&model.draft), {
        let state = state.clone();
        move |draft| {
            change(&state, |model| model.set_draft(draft));
        }
    })
    .with_role(Role::SpinButton)
    .key("date-time-input")
    .on_text_submit({
        let commit = commit.clone();
        move |_| commit()
    });
    if let Some(field) = &mut input.field {
        field.description = Some(model.description().into());
        let state = state.clone();
        field.on_command = Some(Rc::new(move |command| {
            change(&state, |model| model.spin(command))
        }));
    }
    let step = |label: &'static str, backward| {
        let state = state.clone();
        Element::button(label, move || {
            change(&state, |model| {
                model.spin(TextCommand::SpinStep { backward })
            });
        })
    };
    let toggle_calendar = {
        let state = state.clone();
        Element::button(
            if model.calendar.is_some() {
                "Hide calendar"
            } else {
                "Choose date"
            },
            move || {
                change(&state, |model| {
                    model.calendar = model.calendar.is_none().then(|| {
                        let value =
                            DateTimeValue::parse(&model.draft, model.format).unwrap_or(model.value);
                        calendar_for(value.date)
                    });
                });
            },
        )
        .key("date-time-calendar")
    };
    let cancel = {
        let state = state.clone();
        Element::button("Cancel", move || {
            change(&state, DateTimePickerModel::cancel);
        })
    };
    let mut children = vec![
        input,
        Element::row([
            step("Earlier", true),
            step("Later", false),
            toggle_calendar,
            Element::button("Apply", commit),
            cancel,
        ])
        .gap(4.0),
        Element::text(model.description()),
    ];
    if model.invalid {
        children.push(
            Element::text(format!(
                "Enter a valid date and time: {}",
                model.format.pattern()
            ))
            .with_role(Role::Alert),
        );
    }
    if let Some(calendar) = model.calendar {
        let month_button = |label, backward, at_limit| {
            let state = state.clone();
            Element::button(label, move || {
                change(&state, |model| {
                    if let Some(calendar) = &mut model.calendar {
                        match (backward, calendar.view_ym()) {
                            (true, (1, 1)) | (false, (9999, 12)) => {}
                            (true, _) => calendar.prev_month(),
                            (false, _) => calendar.next_month(),
                        }
                    }
                });
            })
            .disabled(at_limit)
        };
        children.push(
            Element::row([
                month_button("Previous month", true, calendar.view_ym() == (1, 1)),
                month_button("Next month", false, calendar.view_ym() == (9999, 12)),
            ])
            .gap(4.0),
        );
        let state = state.clone();
        let viewed = calendar.view_ym();
        children.push(calendar_view(&calendar, config, move |day| {
            change(&state, |model| {
                if model
                    .calendar
                    .is_some_and(|calendar| calendar.view_ym() == viewed)
                    && let Some(date) = CalendarDate::new(viewed.0, viewed.1, day)
                {
                    let time =
                        DateTimeValue::parse(&model.draft, model.format).unwrap_or(model.value);
                    model.set_draft(DateTimeValue { date, ..time }.format(model.format));
                    model.calendar = None;
                }
            });
        }));
    }
    Element::column(children).gap(4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_time_picker_validates_clock_format_offsets_and_civil_boundaries() -> anyhow::Result<()>
    {
        use DateTimeFormat::{Hour12, Hour24};
        use anyhow::Context;
        let parse = |value, format| DateTimeValue::parse(value, format).context("valid date/time");
        let midnight = parse("2024-03-01 12:00:05 AM", Hour12)?;
        let noon = parse("2024-03-01 12:00:05 PM", Hour12)?;
        assert_eq!(midnight.hms(), (0, 0, 5));
        assert_eq!(noon.hms(), (12, 0, 5));
        assert_eq!(&*noon.format(Hour12), "2024-03-01 12:00:05 PM");
        assert_eq!(&*noon.format(Hour24), "2024-03-01 12:00:05");
        for invalid in [
            "2023-02-29 12:00:05 AM",
            "2024-02-29 00:00:05 AM",
            "2024-02-29 01:60:05 AM",
            "2024-02-29 01:00:60 AM",
            "2024-02-29 13:00:05 PM",
            "2024-02-29 01:00:05 PM ",
            "2024-02-2文 01:00:05 PM",
            "2024-02-29 01:00:05 PM extra",
        ] {
            assert!(DateTimeValue::parse(invalid, Hour12).is_none(), "{invalid}");
        }
        assert!(DateTimeValue::parse("2024-02-29 24:00:00", Hour24).is_none());
        let mut picker = DateTimePickerModel::new(midnight, Hour12, 480, 15).context("config")?;
        let utc = picker.utc_value().context("UTC")?;
        assert_eq!(utc.date().ymd(), (2024, 2, 29));
        assert_eq!(utc.hms(), (16, 0, 5));
        picker.spin(TextCommand::SpinStep { backward: true });
        assert_eq!(&*picker.draft, "2024-02-29 11:45:05 PM");
        assert_eq!(picker.value(), midnight);
        assert_eq!(
            picker.commit().context("committed")?.date().ymd(),
            (2024, 2, 29)
        );
        let last_day = parse("2024-12-31 23:59:59", Hour24)?;
        let mut picker = DateTimePickerModel::new(last_day, Hour24, -330, 1).context("config")?;
        assert_eq!(
            picker.utc_value().context("UTC")?.date().ymd(),
            (2025, 1, 1)
        );
        assert_eq!(picker.description(), "YYYY-MM-DD HH:MM:SS (UTC-05:30)");
        picker.spin(TextCommand::SpinStep { backward: false });
        assert_eq!(&*picker.draft, "2025-01-01 00:00:59");
        assert!(DateTimePickerModel::new(noon, Hour24, 841, 1).is_none());
        assert!(DateTimePickerModel::new(noon, Hour24, 0, 0).is_none());
        assert!(DateTimePickerModel::new(noon, Hour24, 0, 1441).is_none());
        let minimum = parse("0001-01-01 00:00:00", Hour24)?;
        let maximum = parse("9999-12-31 23:59:59", Hour24)?;
        assert!(minimum.shifted(-1).is_none());
        assert!(maximum.shifted(1).is_none());
        picker.set_value(maximum);
        assert_eq!(&*picker.draft, "9999-12-31 23:59:59");
        assert!(picker.utc_value().is_none());
        Ok(())
    }
}
