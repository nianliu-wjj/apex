//! Zero-dependency structured logging, span tracing, and diagnostics for Apex.
//!
//! `apex-log` implements the framework observability design specified in
//! `docs/APEX.md` Part 8:
//! - Static callsite caching and compile-time level pruning.
//! - Hierarchical spans with process-local and cross-thread `trace_id` propagation.
//! - Pluggable [`Sink`] implementations ([`StderrSink`], [`TestSink`], [`AsyncSink`]).
//! - Privacy-preserving redaction via [`redact`].

mod callsite;
mod config;
mod error;
mod level;
mod macros;
mod recent;
mod record;
mod runtime;
mod sink;
mod span;

pub use callsite::{Callsite, Interest};
pub use config::{Config, Format, TargetRule};
pub use error::LogError;
pub use level::{Level, STATIC_MAX_LEVEL};
pub use recent::{FaultContext, InteractionSnapshot, RecentEvent, RecentRing};
pub use record::{Field, FieldValue, Record, Redacted, redact};
pub use runtime::{
    dispatch_record, enabled, enabled_for, flush, init, init_from_env, init_from_env_with_prefix,
    init_with_sink, set_max_level, sink_error_count, with_scoped_sink,
};
pub use sink::{
    AsyncSink, CapturedEvent, RollingFileSink, Sink, StderrSink, TestSink, format_record,
};
pub use span::{Span, SpanGuard, current_span_path, current_trace_id, next_trace_id};

pub use crate::{__apex_log_munch, debug, error, info, log, span, trace, warn};
