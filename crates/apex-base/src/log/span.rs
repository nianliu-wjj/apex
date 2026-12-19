//! Thread-local span stack and cross-thread `trace_id` propagation.

use std::cell::RefCell;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::log::level::{Level, STATIC_MAX_LEVEL};
use crate::log::record::{Field, FieldValue};
use crate::log::runtime;

static NEXT_TRACE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
struct ActiveSpan {
    name: &'static str,
    trace_id: u64,
    entered_at: Instant,
    level: Level,
    target: &'static str,
    fields: Vec<(&'static str, String)>,
}

thread_local! {
    static SPAN_STACK: RefCell<Vec<ActiveSpan>> = const { RefCell::new(Vec::new()) };
}

/// Allocates a monotonically increasing process-unique non-zero `trace_id`.
#[must_use]
pub fn next_trace_id() -> u64 {
    let id = NEXT_TRACE_ID.fetch_add(1, Ordering::Relaxed);
    if id == 0 {
        NEXT_TRACE_ID.fetch_add(1, Ordering::Relaxed)
    } else {
        id
    }
}

/// Returns the active thread-local `trace_id`, or `0` when outside any span.
#[must_use]
pub fn current_trace_id() -> u64 {
    SPAN_STACK.with(|stack| stack.borrow().last().map_or(0, |active| active.trace_id))
}

/// Formats the current thread's active span stack into a `parent>child` breadcrumb string.
#[must_use]
pub fn current_span_path() -> String {
    let mut out = String::new();
    write_current_span_path(&mut out);
    out
}

pub(crate) fn write_current_span_path(buf: &mut String) {
    SPAN_STACK.with(|stack| {
        let guard = stack.borrow();
        for (index, item) in guard.iter().enumerate() {
            if index > 0 {
                buf.push('>');
            }
            buf.push_str(item.name);
        }
    });
}

/// A named diagnostic execution scope that tracks hierarchy, elapsed duration, structured fields,
/// and `trace_id`.
#[derive(Debug, Clone)]
pub struct Span {
    name: &'static str,
    target: &'static str,
    level: Level,
    trace_id: u64,
    enabled: bool,
    file: &'static str,
    line: u32,
    fields: Vec<(&'static str, String)>,
}

impl Span {
    /// Creates a new span, inheriting the current thread's `trace_id` or allocating a root id.
    ///
    /// When the span's level is disabled, creation stays allocation-free and returns a no-op span.
    #[must_use]
    pub fn new(
        level: Level,
        name: &'static str,
        target: &'static str,
        file: &'static str,
        line: u32,
    ) -> Self {
        if level as u8 > STATIC_MAX_LEVEL as u8 || !runtime::enabled_for(level, target) {
            return Self::disabled(name, target, level, file, line);
        }
        let inherited = current_trace_id();
        let trace_id = if inherited != 0 {
            inherited
        } else {
            next_trace_id()
        };
        Self {
            name,
            target,
            level,
            trace_id,
            enabled: true,
            file,
            line,
            fields: Vec::new(),
        }
    }

    /// Creates a span that explicitly continues a `trace_id` propagated from another thread.
    #[must_use]
    pub fn with_trace_id(
        level: Level,
        name: &'static str,
        target: &'static str,
        trace_id: u64,
        file: &'static str,
        line: u32,
    ) -> Self {
        if level as u8 > STATIC_MAX_LEVEL as u8 || !runtime::enabled_for(level, target) {
            return Self::disabled(name, target, level, file, line);
        }
        let effective_trace = if trace_id != 0 {
            trace_id
        } else {
            next_trace_id()
        };
        Self {
            name,
            target,
            level,
            trace_id: effective_trace,
            enabled: true,
            file,
            line,
            fields: Vec::new(),
        }
    }

    const fn disabled(
        name: &'static str,
        target: &'static str,
        level: Level,
        file: &'static str,
        line: u32,
    ) -> Self {
        Self {
            name,
            target,
            level,
            trace_id: 0,
            enabled: false,
            file,
            line,
            fields: Vec::new(),
        }
    }

    /// Attaches a structured key-value metadata field to this span (allocation-free when disabled).
    #[must_use]
    pub fn with_field(mut self, key: &'static str, value: impl fmt::Display) -> Self {
        if self.enabled {
            self.fields.push((key, value.to_string()));
        }
        self
    }

    /// Structured metadata fields attached to this span.
    #[must_use]
    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }

    /// Returns the span name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Returns the span target.
    #[must_use]
    pub const fn target(&self) -> &'static str {
        self.target
    }

    /// Returns the span severity level.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// Returns the span trace identifier (`0` if disabled).
    #[must_use]
    pub const fn trace_id(&self) -> u64 {
        self.trace_id
    }

    /// Returns whether this span is active.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enters the span on the current thread, returning an RAII [`SpanGuard`].
    #[must_use]
    pub fn enter(&self) -> SpanGuard {
        if !self.enabled {
            return SpanGuard {
                active: false,
                file: self.file,
                line: self.line,
            };
        }
        SPAN_STACK.with(|stack| {
            stack.borrow_mut().push(ActiveSpan {
                name: self.name,
                trace_id: self.trace_id,
                entered_at: Instant::now(),
                level: self.level,
                target: self.target,
                fields: self.fields.clone(),
            });
        });
        SpanGuard {
            active: true,
            file: self.file,
            line: self.line,
        }
    }
}

/// RAII guard that exits the entered [`Span`] when dropped.
#[derive(Debug)]
pub struct SpanGuard {
    active: bool,
    file: &'static str,
    line: u32,
}

impl Drop for SpanGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        let popped = SPAN_STACK.with(|stack| stack.borrow_mut().pop());
        if let Some(span) = popped
            && runtime::spans_logging_enabled()
        {
            let busy_us = span.entered_at.elapsed().as_micros();
            let busy_u64 = u64::try_from(busy_us).unwrap_or(u64::MAX);
            let mut fields = Vec::with_capacity(2 + span.fields.len());
            fields.push(Field::new("span_name", FieldValue::Str(span.name)));
            fields.push(Field::new("time.busy_us", FieldValue::Unsigned(busy_u64)));
            for (key, value) in &span.fields {
                fields.push(Field::new(key, FieldValue::Str(value.as_str())));
            }
            runtime::dispatch_with_trace(
                span.level,
                span.target,
                format_args!("span.close"),
                &fields,
                span.trace_id,
                self.file,
                self.line,
            );
        }
    }
}
