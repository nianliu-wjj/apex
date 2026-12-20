//! Global logger registry, fast atomic filtering, and thread-scoped test sinks.

use std::cell::RefCell;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::log::config::Config;
use crate::log::error::LogError;
use crate::log::level::{Level, STATIC_MAX_LEVEL};
use crate::log::record::{Field, Record};
use crate::log::sink::{Sink, StderrSink};
use crate::log::span;

static INITIALIZED: AtomicBool = AtomicBool::new(false);
static GLOBAL_MAX_LEVEL: AtomicU8 = AtomicU8::new(Level::Warn as u8);
static FILTER_EPOCH: AtomicU64 = AtomicU64::new(1);
static SPANS_ENABLED: AtomicBool = AtomicBool::new(false);
static SINK_ERRORS: AtomicU64 = AtomicU64::new(0);

struct GlobalState {
    config: RwLock<Config>,
    sink: RwLock<Arc<dyn Sink>>,
}

static STATE: OnceLock<GlobalState> = OnceLock::new();

struct ScopedSinkOverride {
    config: Config,
    sink: Arc<dyn Sink>,
}

thread_local! {
    static SCOPED_OVERRIDE: RefCell<Option<ScopedSinkOverride>> = const { RefCell::new(None) };
    static SPAN_PATH_BUF: RefCell<String> = RefCell::new(String::with_capacity(64));
}

fn global_state() -> &'static GlobalState {
    STATE.get_or_init(|| {
        let config = Config::new();
        let sink: Arc<dyn Sink> = Arc::new(StderrSink::new(config.clone()));
        GlobalState {
            config: RwLock::new(config),
            sink: RwLock::new(sink),
        }
    })
}

/// Initializes the global logger using the default [`StderrSink`].
///
/// # Errors
/// Returns [`LogError::AlreadyInitialized`] if called more than once in the same process.
pub fn init(config: Config) -> Result<(), LogError> {
    let sink = Arc::new(StderrSink::new(config.clone()));
    init_with_sink(config, sink)
}

/// Initializes the global logger from `APEX_LOG*` environment variables.
///
/// # Errors
/// Returns [`LogError`] on malformed directives or duplicate initialization.
pub fn init_from_env() -> Result<(), LogError> {
    init_from_env_with_prefix("APEX_LOG")
}

/// Initializes the global logger from `<prefix>*` environment variables for project-agnostic reuse.
///
/// # Errors
/// Returns [`LogError`] on malformed directives or duplicate initialization.
pub fn init_from_env_with_prefix(prefix: &str) -> Result<(), LogError> {
    let config = Config::from_env_with_prefix(prefix)?;
    init(config)
}

/// Initializes the global logger with a custom [`Sink`] implementation.
///
/// # Errors
/// Returns [`LogError::AlreadyInitialized`] if called more than once in the same process.
pub fn init_with_sink(config: Config, sink: Arc<dyn Sink>) -> Result<(), LogError> {
    if INITIALIZED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(LogError::AlreadyInitialized);
    }
    let state = global_state();
    let max_level = config.max_effective_level();
    SPANS_ENABLED.store(config.spans(), Ordering::Release);
    if let Ok(mut cfg_guard) = state.config.write() {
        *cfg_guard = config;
    }
    if let Ok(mut sink_guard) = state.sink.write() {
        *sink_guard = sink;
    }
    GLOBAL_MAX_LEVEL.store(max_level.as_u8(), Ordering::Release);
    FILTER_EPOCH.fetch_add(1, Ordering::AcqRel);
    Ok(())
}

/// Updates the global default verbosity ceiling at runtime and invalidates cached callsites.
pub fn set_max_level(level: Level) {
    let state = global_state();
    let effective_max = if let Ok(mut cfg_guard) = state.config.write() {
        cfg_guard.set_level(level);
        cfg_guard.max_effective_level()
    } else {
        level
    };
    GLOBAL_MAX_LEVEL.store(effective_max.as_u8(), Ordering::Release);
    FILTER_EPOCH.fetch_add(1, Ordering::AcqRel);
}

/// Returns true if `level` passes the compile-time and runtime global verbosity ceiling.
#[inline]
#[must_use]
pub fn enabled(level: Level) -> bool {
    if level == Level::Off || level as u8 > STATIC_MAX_LEVEL as u8 {
        return false;
    }
    fast_global_check(level)
}

#[inline]
pub(crate) fn fast_global_check(level: Level) -> bool {
    if has_scoped_override() {
        return true;
    }
    level as u8 <= GLOBAL_MAX_LEVEL.load(Ordering::Relaxed)
}

#[inline]
pub(crate) fn filter_epoch() -> u64 {
    FILTER_EPOCH.load(Ordering::Acquire)
}

pub(crate) fn spans_logging_enabled() -> bool {
    let scoped = SCOPED_OVERRIDE.with(|slot| slot.borrow().as_ref().map(|s| s.config.spans()));
    scoped.unwrap_or_else(|| SPANS_ENABLED.load(Ordering::Relaxed))
}

fn has_scoped_override() -> bool {
    SCOPED_OVERRIDE.with(|slot| slot.borrow().is_some())
}

/// Evaluates whether a specific `(level, target)` pair is currently enabled.
#[must_use]
pub fn enabled_for(level: Level, target: &str) -> bool {
    if level == Level::Off || level as u8 > STATIC_MAX_LEVEL as u8 {
        return false;
    }
    let scoped = SCOPED_OVERRIDE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|entry| level <= entry.config.effective_level_for(target))
    });
    if let Some(decision) = scoped {
        return decision;
    }
    let state = global_state();
    match state.config.read() {
        Ok(cfg) => level <= cfg.effective_level_for(target),
        Err(_) => level as u8 <= GLOBAL_MAX_LEVEL.load(Ordering::Relaxed),
    }
}

/// Flushes the active sink on the current thread (scoped override if present, else global sink).
pub fn flush() {
    let scoped_sink =
        SCOPED_OVERRIDE.with(|slot| slot.borrow().as_ref().map(|s| Arc::clone(&s.sink)));
    if let Some(sink) = scoped_sink {
        sink.flush();
        return;
    }
    let state = global_state();
    let sink = match state.sink.read() {
        Ok(guard) => Arc::clone(&guard),
        Err(_) => {
            SINK_ERRORS.fetch_add(1, Ordering::Relaxed);
            return;
        }
    };
    sink.flush();
}

/// Returns the total count of internal sink lookup errors observed.
#[must_use]
pub fn sink_error_count() -> u64 {
    SINK_ERRORS.load(Ordering::Relaxed)
}

/// Executes `f` with a thread-local sink and config override for isolated unit/headless assertions.
pub fn with_scoped_sink<R>(config: Config, sink: Arc<dyn Sink>, f: impl FnOnce() -> R) -> R {
    let previous = SCOPED_OVERRIDE.with(|slot| {
        slot.borrow_mut()
            .replace(ScopedSinkOverride { config, sink })
    });
    FILTER_EPOCH.fetch_add(1, Ordering::AcqRel);
    struct RestoreGuard(Option<ScopedSinkOverride>);
    impl Drop for RestoreGuard {
        fn drop(&mut self) {
            let prev = self.0.take();
            SCOPED_OVERRIDE.with(|slot| {
                *slot.borrow_mut() = prev;
            });
            FILTER_EPOCH.fetch_add(1, Ordering::AcqRel);
        }
    }
    let _restore = RestoreGuard(previous);
    f()
}

/// Dispatches a log event using the current thread's span stack and `trace_id`.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_record(
    level: Level,
    target: &str,
    message: fmt::Arguments<'_>,
    fields: &[Field<'_>],
    file: &str,
    line: u32,
) {
    let trace_id = span::current_trace_id();
    dispatch_with_trace(level, target, message, fields, trace_id, file, line);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_with_trace(
    level: Level,
    target: &str,
    message: fmt::Arguments<'_>,
    fields: &[Field<'_>],
    trace_id: u64,
    file: &str,
    line: u32,
) {
    if !enabled_for(level, target) {
        return;
    }
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());

    let sink = SCOPED_OVERRIDE
        .with(|slot| slot.borrow().as_ref().map(|entry| Arc::clone(&entry.sink)))
        .or_else(|| {
            let state = global_state();
            match state.sink.read() {
                Ok(guard) => Some(Arc::clone(&guard)),
                Err(_) => {
                    SINK_ERRORS.fetch_add(1, Ordering::Relaxed);
                    None
                }
            }
        });

    let Some(sink) = sink else {
        return;
    };

    SPAN_PATH_BUF.with(|cell| {
        let mut span_path = cell.borrow_mut();
        span_path.clear();
        span::write_current_span_path(&mut span_path);
        let record = Record::new(
            ts_ms, level, target, message, fields, &span_path, trace_id, file, line,
        );
        sink.write(&record);
    });
}
