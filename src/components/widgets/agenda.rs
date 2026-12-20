use std::collections::BTreeMap;
use std::rc::Rc;

use apex::reactive::{Reactive, Signal};

use crate::components::section_list::SectionRows;
use crate::components::{AccessibilityState, ColorToken, Element, ListSection, Role, UiError};

use super::CalendarDate;

type Days = BTreeMap<CalendarDate, Vec<Rc<str>>>;

/// A scheduled item on a civil date.
#[derive(Clone)]
pub struct AgendaEntry {
    date: CalendarDate,
    title: Rc<str>,
}

impl AgendaEntry {
    /// Creates an entry with a Gregorian date and a visible title.
    #[must_use]
    pub fn new(date: CalendarDate, title: impl Into<Rc<str>>) -> Self {
        Self {
            date,
            title: title.into(),
        }
    }
}

/// Requests emitted by the agenda control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgendaEvent {
    /// The user activated a date heading or an entry on that date.
    Select(CalendarDate),
    /// The user asked to add an entry on the selected date.
    Add(CalendarDate),
}

/// Reactive day-grouped agenda with a selection independent of its entry source.
#[derive(Clone)]
pub struct AgendaView {
    entries: Signal<Rc<Days>>,
    selected_date: Signal<Option<CalendarDate>>,
}

impl AgendaView {
    /// Creates an agenda using the UI's reactive graph. Entries on one date keep input order.
    pub fn new(
        graph: &Reactive,
        entries: impl IntoIterator<Item = AgendaEntry>,
        selected_date: Option<CalendarDate>,
    ) -> Self {
        Self {
            entries: graph.signal(group(entries)),
            selected_date: graph.signal(selected_date),
        }
    }

    /// Replaces entries without changing the selected date or emitting a user event.
    pub fn replace_entries(&self, entries: impl IntoIterator<Item = AgendaEntry>) {
        self.entries.set(group(entries));
    }

    /// Returns the selected date, including a date with no entries.
    #[must_use]
    pub fn selected_date(&self) -> Option<CalendarDate> {
        self.selected_date.get()
    }

    /// Selects a date or clears selection without emitting a user event.
    pub fn set_selected_date(&self, date: Option<CalendarDate>) {
        self.selected_date.set(date);
    }

    /// Renders day headings and entries in chronological day order, with a bounded viewport.
    /// A selected day without entries is retained; Add is enabled only when a day is selected.
    /// Render inside a reactive view so updates refresh the rows and empty state.
    /// # Errors
    /// Returns an error if the total number of virtual rows exceeds the list limit.
    pub fn view(&self, on_event: impl Fn(AgendaEvent) + 'static) -> Result<Element, UiError> {
        const ROW_HEIGHT: f32 = 26.0;
        let entries = self.entries.get();
        let selected = self.selected_date();
        let event = Rc::new(on_event);
        let mut dates: Vec<_> = entries.keys().copied().collect();
        if let Some(date) = selected
            && let Err(index) = dates.binary_search(&date)
        {
            dates.insert(index, date);
        }
        let sections = dates
            .iter()
            .map(|date| {
                let label: Rc<str> = date.to_iso().into();
                ListSection::new(
                    Rc::clone(&label),
                    label,
                    entries.get(date).map_or(0, Vec::len),
                )
            })
            .collect();
        let rows = SectionRows::new(sections, false, |_| false);
        let empty = entries.is_empty();
        let height = ROW_HEIGHT * rows.starts[dates.len()].clamp(1, 6) as f32;
        let list = rows
            .view(ROW_HEIGHT, {
                let (model, event) = (self.clone(), Rc::clone(&event));
                move |section, day, _, index| {
                    let date = dates[day];
                    let (key, label, role) = match index {
                        Some(index) => (
                            format!("entry:{}:{index}", section.label),
                            Rc::clone(&entries[&date][index]),
                            Role::ListItem,
                        ),
                        None => (
                            format!("date:{}", section.label),
                            Rc::clone(&section.label),
                            Role::Heading,
                        ),
                    };
                    let active = selected == Some(date);
                    let row = Element::text(label)
                        .with_role(role)
                        .key(key)
                        .padding(4.0)
                        .accessibility_state(AccessibilityState::Selected(active))
                        .on_activate({
                            let (model, event) = (model.clone(), Rc::clone(&event));
                            move || {
                                model.set_selected_date(Some(date));
                                event(AgendaEvent::Select(date));
                            }
                        });
                    if active {
                        row.background_token(ColorToken::Selected)
                            .foreground_token(ColorToken::OnSelected)
                    } else if role == Role::Heading {
                        row.background_token(ColorToken::Layer)
                    } else {
                        row
                    }
                }
            })?
            .height(height);
        let add = Element::button("Add event", {
            let date = self.selected_date.clone();
            move || {
                if let Some(date) = date.get() {
                    event(AgendaEvent::Add(date));
                }
            }
        })
        .disabled(selected.is_none());
        Ok(Element::column(
            [list]
                .into_iter()
                .chain(empty.then(|| Element::text("No events scheduled").with_role(Role::Status)))
                .chain([add]),
        )
        .gap(4.0))
    }
}

fn group(entries: impl IntoIterator<Item = AgendaEntry>) -> Rc<Days> {
    let mut days = BTreeMap::<_, Vec<_>>::new();
    for AgendaEntry { date, title } in entries {
        days.entry(date).or_default().push(title);
    }
    Rc::new(days)
}
