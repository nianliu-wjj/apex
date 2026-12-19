//! The search field composes the retained single-line editor with caller-provided suggestions.

use std::rc::Rc;

use apex::layout::style::Position;
use apex::layout::style_helpers::length;
use apex::reactive::Signal;
use apex::text::MAX_TEXT_BYTES;

use crate::components::edit::valid_text;
use crate::components::{AccessibilityState, ColorToken, Element, Role, TextCommand, UiConfig};

const SUGGESTIONS: usize = 8;

/// A committed user intent. Preedit text never produces one of these events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchBoxEvent {
    /// Requests suggestions for the current nonblank query and its revision.
    Suggest {
        /// The committed query with surrounding whitespace removed.
        query: Rc<str>,
        /// Pass this to `SearchBoxModel::set_suggestions`.
        revision: u64,
    },
    /// Searches for the trimmed query or a chosen suggestion, with its revision.
    Submit {
        /// The submitted value with surrounding whitespace removed.
        query: Rc<str>,
        /// Pass this to `SearchBoxModel::finish_submission`.
        revision: u64,
    },
    /// Clears the query and discards its pending suggestions.
    Clear,
}

/// Retained query, loading state and keyboard cursor for a single SearchBox.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SearchBoxModel {
    query: Rc<str>,
    revision: u64,
    loading: bool,
    submitted: bool,
    suggestions: Rc<[Rc<str>]>,
    active: Option<usize>,
}

impl SearchBoxModel {
    /// The committed value (including whitespace while editing).
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Stamp a suggestion request with this value before starting asynchronous work.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Replaces the controlled query, returning `false` for invalid or identical values.
    pub fn set_query(&mut self, query: impl Into<Rc<str>>) -> bool {
        let query = query.into();
        if !valid_text(&query, MAX_TEXT_BYTES) || self.query == query {
            return false;
        }
        *self = Self {
            query,
            revision: self.revision.wrapping_add(1),
            ..Self::default()
        };
        true
    }

    /// Displays loading for this query, disabling confirmation but not editing or clearing.
    /// Returns `false` for a stale revision or a blank query.
    pub fn set_loading(&mut self, revision: u64, loading: bool) -> bool {
        if revision != self.revision || self.query.trim().is_empty() {
            return false;
        }
        self.loading = loading;
        true
    }

    /// Replaces the suggestion list, clears loading and resets keyboard selection.
    /// Only the first eight supplied entries are considered; invalid and blank entries are omitted.
    /// A response for an old revision never replaces the current results.
    pub fn set_suggestions<T: Into<Rc<str>>>(
        &mut self,
        revision: u64,
        suggestions: impl IntoIterator<Item = T>,
    ) -> bool {
        if !self.set_loading(revision, false) {
            return false;
        }
        self.suggestions = suggestions
            .into_iter()
            .take(SUGGESTIONS)
            .map(Into::into)
            .filter(|value| !value.trim().is_empty() && valid_text(value, MAX_TEXT_BYTES))
            .collect();
        self.active = None;
        true
    }

    /// Acknowledge completion to allow a deliberate retry of the unchanged query.
    pub fn finish_submission(&mut self, revision: u64) {
        if revision == self.revision {
            self.submitted = false;
        }
    }

    fn step(&mut self, backward: bool) {
        let Some(last) = self
            .suggestions
            .len()
            .checked_sub(1)
            .filter(|_| !self.loading)
        else {
            return;
        };
        self.active = Some(match (self.active, backward) {
            (Some(index), true) => index.saturating_sub(1),
            (Some(index), false) => (index + 1).min(last),
            (None, true) => last,
            (None, false) => 0,
        });
    }

    fn submit(&mut self, suggestion: Option<Rc<str>>) -> Option<SearchBoxEvent> {
        if self.loading
            || self.query.trim().is_empty()
            || (self.submitted
                && suggestion
                    .as_deref()
                    .is_none_or(|value| value.trim() == self.query.trim()))
        {
            return None;
        }
        if let Some(value) = suggestion {
            self.set_query(value);
            self.suggestions = Rc::default();
            self.active = None;
        }
        self.submitted = true;
        Some(SearchBoxEvent::Submit {
            query: Rc::from(self.query.trim()),
            revision: self.revision,
        })
    }
}

fn apply(
    state: &Signal<SearchBoxModel>,
    on_event: &dyn Fn(SearchBoxEvent),
    change: impl FnOnce(&mut SearchBoxModel) -> Option<SearchBoxEvent>,
) -> bool {
    let before = state.get();
    let mut after = before.clone();
    let event = change(&mut after);
    let changed = before != after;
    if changed {
        state.set(after);
    }
    if let Some(event) = event {
        on_event(event);
    }
    changed
}

/// Renders a named search field with its visual placeholder, clear button, and suggestions.
/// Enter submits (or accepts the highlighted suggestion); Up/Down select without moving
/// text focus, and Escape clears after any active IME composition has been cancelled.
/// A submitted value is deduplicated until edited, cleared, or acknowledged by its owner.
pub fn search_box_view(
    state: &Signal<SearchBoxModel>,
    label: &str,
    placeholder: &str,
    config: &UiConfig,
    on_event: impl Fn(SearchBoxEvent) + 'static,
) -> Element {
    let model = state.get();
    let on_event: Rc<dyn Fn(SearchBoxEvent)> = Rc::new(on_event);
    let state = state.clone();
    let clear = {
        let (state, on_event) = (state.clone(), Rc::clone(&on_event));
        move || {
            apply(&state, &*on_event, |model| {
                model.set_query("").then_some(SearchBoxEvent::Clear)
            })
        }
    };
    let mut input = Element::text_input(label, Rc::clone(&model.query), {
        let (state, on_event) = (state.clone(), Rc::clone(&on_event));
        move |query| {
            apply(&state, &*on_event, |model| {
                if !model.set_query(query) || model.query.trim().is_empty() {
                    return None;
                }
                Some(SearchBoxEvent::Suggest {
                    query: Rc::from(model.query.trim()),
                    revision: model.revision,
                })
            });
        }
    })
    .with_role(Role::SearchInput)
    .key("search-input")
    .on_text_submit({
        let (state, on_event) = (state.clone(), Rc::clone(&on_event));
        move |_| {
            apply(&state, &*on_event, |model| {
                model.submit(
                    model
                        .active
                        .and_then(|index| model.suggestions.get(index))
                        .cloned(),
                )
            });
        }
    });
    if let Some(field) = &mut input.field {
        field.placeholder = (!placeholder.is_empty() && valid_text(placeholder, MAX_TEXT_BYTES))
            .then(|| Rc::from(placeholder));
        let (state, on_event, clear) = (state.clone(), Rc::clone(&on_event), clear.clone());
        field.on_command = Some(Rc::new(move |command| match command {
            TextCommand::SearchClear => clear(),
            TextCommand::SearchStep { backward } => apply(&state, &*on_event, |model| {
                model.step(backward);
                None
            }),
            _ => false,
        }));
    }
    let clear_button = Element::button("Clear search", move || {
        clear();
    })
    .quiet_button(false)
    .disabled(model.query.is_empty());
    let revision = model.revision;
    let suggestions = model.suggestions.iter().enumerate().map(|(index, value)| {
        let (state, on_event, choice) = (state.clone(), Rc::clone(&on_event), Rc::clone(value));
        let active = model.active == Some(index);
        Element::button(Rc::clone(value), move || {
            apply(&state, &*on_event, |model| {
                if model.revision != revision || model.suggestions.get(index) != Some(&choice) {
                    return None;
                }
                model.submit(Some(Rc::clone(&choice)))
            });
        })
        .disabled(model.loading)
        .accessibility_state(AccessibilityState::Selected(active))
        .quiet_button(active)
    });
    let status = if model.loading {
        "Searching…".to_owned()
    } else if model.query.trim().is_empty() {
        "Enter a search query".to_owned()
    } else if let Some(value) = model.active.and_then(|index| model.suggestions.get(index)) {
        format!("Suggestion: {value}")
    } else if model.suggestions.is_empty() {
        "No suggestions".to_owned()
    } else {
        format!("Suggestions available: {}", model.suggestions.len())
    };
    Element::column(
        [
            Element::row([search_icon(), input, clear_button]).gap(4.0),
            Element::text(status).with_role(Role::Status),
        ]
        .into_iter()
        .chain(suggestions),
    )
    .gap(4.0)
    .theme(config.theme())
    .direction(config.direction())
}

fn search_icon() -> Element {
    let circle = |x, y, diameter, color| {
        let mut part = Element::column([])
            .width(diameter)
            .height(diameter)
            .radius(diameter / 2.0)
            .background_token(color);
        part.style.position = Position::Absolute;
        part.style.inset.left = length(x);
        part.style.inset.top = length(y);
        part
    };
    Element::column([
        circle(4.0, 11.0, 12.0, ColorToken::Text),
        circle(6.0, 13.0, 8.0, ColorToken::Surface),
        circle(13.0, 20.0, 3.0, ColorToken::Text),
        circle(15.0, 22.0, 3.0, ColorToken::Text),
    ])
    .width(22.0)
    .height(36.0)
    .background_token(ColorToken::Surface)
    .radius(4.0)
}
