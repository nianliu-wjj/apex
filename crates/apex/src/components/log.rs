use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use apex::layout::style_helpers::length;
use apex::reactive::{Reactive, Signal};

use crate::components::{Element, Role, UiError};

/// Severity order used by the log's inclusive filter.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum LogLevel {
    /// Finest-grained diagnostics.
    #[default]
    Trace,
    /// Debug diagnostics.
    Debug,
    /// Informational record.
    Info,
    /// Warning that does not stop the operation.
    Warn,
    /// Error; updates the log's assertive live region.
    Error,
}

/// A level and plain-text message to append to a [`Log`].
pub struct LogEntry {
    level: LogLevel,
    message: Rc<str>,
}

impl LogEntry {
    /// Creates a log record.
    pub fn new(level: LogLevel, message: impl Into<Rc<str>>) -> Self {
        Self {
            level,
            message: message.into(),
        }
    }
}

/// Mutations emitted after the log model has been updated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogEvent {
    /// Number appended before any oldest-first eviction (one event per batch).
    Append(usize),
    /// All records were cleared.
    Clear,
    /// The inclusive minimum severity changed.
    Filter(LogLevel),
}

#[derive(Default)]
struct Buffer {
    entries: VecDeque<LogEntry>,
    visible: VecDeque<u64>,
    next_id: u64,
    min_level: LogLevel,
    auto_scroll: bool,
    tail: Rc<()>,
    latest_error: Rc<str>,
}

impl Buffer {
    fn first_id(&self) -> u64 {
        self.next_id.wrapping_sub(self.entries.len() as u64)
    }
}

/// A bounded append-only log with an independently filtered, virtualized viewport.
#[derive(Clone)]
pub struct Log {
    data: Rc<RefCell<Buffer>>,
    revision: Signal<u64>,
    max_entries: usize,
    on_event: Option<Rc<dyn Fn(LogEvent)>>,
}

impl Log {
    /// Starts empty with all severities visible and auto-scroll enabled.
    ///
    /// `max_entries` bounds all retained entries, regardless of filter; zero disables recording.
    #[must_use]
    pub fn new(graph: &Reactive, max_entries: usize) -> Self {
        Self {
            data: Rc::new(RefCell::new(Buffer {
                auto_scroll: true,
                ..Buffer::default()
            })),
            revision: graph.signal(0),
            max_entries,
            on_event: None,
        }
    }

    /// Handles mutations made through this handle or its subsequent clones.
    #[must_use]
    pub fn on_event(mut self, handler: impl Fn(LogEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(handler));
        self
    }

    /// Appends one message, dropping the oldest record if full.
    pub fn append(&self, level: LogLevel, message: impl Into<Rc<str>>) {
        self.extend([LogEntry::new(level, message)]);
    }

    /// Appends in order, issuing one notification and following the tail at most once.
    /// The last error in a batch is announced.
    pub fn extend(&self, entries: impl IntoIterator<Item = LogEntry>) {
        if self.max_entries == 0 {
            return;
        }
        let mut count = 0;
        let mut latest_error = None;
        let mut follow = false;
        for entry in entries {
            let mut data = self.data.borrow_mut();
            if data.entries.len() == self.max_entries {
                if data.visible.front().copied() == Some(data.first_id()) {
                    data.visible.pop_front();
                }
                data.entries.pop_front();
            }
            let id = data.next_id;
            data.next_id = id.wrapping_add(1);
            if entry.level >= data.min_level {
                data.visible.push_back(id);
                follow = true;
            }
            if entry.level == LogLevel::Error {
                latest_error = Some((id, Rc::clone(&entry.message)));
            }
            data.entries.push_back(entry);
            count += 1;
        }
        if count != 0 {
            let mut data = self.data.borrow_mut();
            if follow && data.auto_scroll {
                data.tail = Rc::new(());
            }
            if let Some((id, message)) = latest_error {
                data.latest_error = format!("Error #{}: {message}", id.wrapping_add(1)).into();
            }
            drop(data);
            self.changed(Some(LogEvent::Append(count)));
        }
    }

    /// Clears retained records and the current error announcement without changing the filter.
    pub fn clear(&self) {
        let mut data = self.data.borrow_mut();
        if data.entries.is_empty() {
            return;
        }
        data.entries.clear();
        data.visible.clear();
        data.latest_error = Rc::default();
        drop(data);
        self.changed(Some(LogEvent::Clear));
    }

    /// Filters retained records without deleting those below `level`.
    pub fn set_min_level(&self, level: LogLevel) {
        let mut data = self.data.borrow_mut();
        if data.min_level == level {
            return;
        }
        data.min_level = level;
        let first = data.first_id();
        data.visible = data
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.level >= level)
            .map(|(index, _)| first.wrapping_add(index as u64))
            .collect();
        drop(data);
        self.changed(Some(LogEvent::Filter(level)));
    }

    /// Follows new records that match the filter. Enabling immediately jumps to the tail.
    pub fn set_auto_scroll(&self, enabled: bool) {
        let mut data = self.data.borrow_mut();
        if data.auto_scroll != enabled {
            data.auto_scroll = enabled;
            if enabled {
                data.tail = Rc::new(());
            }
            drop(data);
            self.changed(None);
        }
    }

    /// Builds a fixed-row-height log and its persistent error live region.
    /// Give the result a bounded height; the viewport takes the space above the announcement row.
    ///
    /// # Errors
    /// Rejects an invalid row height or more than ten million visible records.
    pub fn view(&self, row_height: f32) -> Result<Element, UiError> {
        self.revision.get();
        let data = self.data.borrow();
        let source = Rc::clone(&self.data);
        let mut viewport = Element::virtual_list(data.visible.len(), row_height, move |index| {
            let data = source.borrow();
            let Some(&id) = data.visible.get(index) else {
                return Element::text("");
            };
            let entry = &data.entries[id.wrapping_sub(data.first_id()) as usize];
            Element::text(format!("{:?}: {}", entry.level, entry.message)).key(id.to_string())
        })?
        .with_role(Role::Scroll)
        .keyboard_scroll(true)
        .scrollbar(true);
        viewport.style.flex_grow = 1.0;
        viewport.style.flex_basis = length(0.0);
        viewport.style.min_size.height = length(0.0);
        if let Some(rows) = &mut viewport.rows
            && data.auto_scroll
        {
            rows.end_revision = Some(Rc::clone(&data.tail));
            rows.scroll_to_end = true;
        }
        let mut announcement = Element::text(Rc::clone(&data.latest_error))
            .with_role(Role::Alert)
            .height(row_height)
            .clip(true);
        announcement.style.flex_shrink = 0.0;
        Ok(Element::column([viewport, announcement]))
    }

    fn changed(&self, event: Option<LogEvent>) {
        self.revision
            .update(|revision| *revision = revision.wrapping_add(1));
        if let (Some(handler), Some(event)) = (&self.on_event, event) {
            handler(event);
        }
    }
}
