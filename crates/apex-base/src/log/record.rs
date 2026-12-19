//! Structured log records, typed field values, and privacy redaction helpers.

use std::fmt;

use crate::log::level::Level;

/// A structured field value attached to a log [`Record`] or span.
#[derive(Clone, Copy)]
pub enum FieldValue<'a> {
    /// Signed 64-bit integer value.
    Signed(i64),
    /// Unsigned 64-bit integer value.
    Unsigned(u64),
    /// 64-bit floating point value.
    Float(f64),
    /// Boolean value.
    Bool(bool),
    /// Borrowed UTF-8 string slice.
    Str(&'a str),
    /// Lazy [`fmt::Display`] formatter reference.
    Display(&'a dyn fmt::Display),
    /// Lazy [`fmt::Debug`] formatter reference.
    Debug(&'a dyn fmt::Debug),
}

impl fmt::Debug for FieldValue<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Signed(v) => f.debug_tuple("Signed").field(v).finish(),
            Self::Unsigned(v) => f.debug_tuple("Unsigned").field(v).finish(),
            Self::Float(v) => f.debug_tuple("Float").field(v).finish(),
            Self::Bool(v) => f.debug_tuple("Bool").field(v).finish(),
            Self::Str(v) => f.debug_tuple("Str").field(v).finish(),
            Self::Display(v) => write!(f, "Display({v})"),
            Self::Debug(v) => write!(f, "Debug({v:?})"),
        }
    }
}

impl fmt::Display for FieldValue<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Signed(v) => write!(f, "{v}"),
            Self::Unsigned(v) => write!(f, "{v}"),
            Self::Float(v) => write!(f, "{v}"),
            Self::Bool(v) => write!(f, "{v}"),
            Self::Str(v) => f.write_str(v),
            Self::Display(v) => fmt::Display::fmt(v, f),
            Self::Debug(v) => fmt::Debug::fmt(v, f),
        }
    }
}

/// Key-value metadata pair carried by a [`Record`].
#[derive(Debug, Clone, Copy)]
pub struct Field<'a> {
    key: &'a str,
    value: FieldValue<'a>,
}

impl<'a> Field<'a> {
    /// Creates a new key-value log field.
    #[must_use]
    pub const fn new(key: &'a str, value: FieldValue<'a>) -> Self {
        Self { key, value }
    }

    /// Returns the field key name.
    #[must_use]
    pub const fn key(&self) -> &'a str {
        self.key
    }

    /// Returns the field value.
    #[must_use]
    pub const fn value(&self) -> FieldValue<'a> {
        self.value
    }
}

/// Immutable borrowed log event passed to [`crate::log::Sink::write`].
#[derive(Debug, Clone, Copy)]
pub struct Record<'a> {
    timestamp_ms: u128,
    level: Level,
    target: &'a str,
    message: fmt::Arguments<'a>,
    fields: &'a [Field<'a>],
    span_path: &'a str,
    trace_id: u64,
    file: &'a str,
    line: u32,
}

impl<'a> Record<'a> {
    /// Constructs a new borrowed log record.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub const fn new(
        timestamp_ms: u128,
        level: Level,
        target: &'a str,
        message: fmt::Arguments<'a>,
        fields: &'a [Field<'a>],
        span_path: &'a str,
        trace_id: u64,
        file: &'a str,
        line: u32,
    ) -> Self {
        Self {
            timestamp_ms,
            level,
            target,
            message,
            fields,
            span_path,
            trace_id,
            file,
            line,
        }
    }

    /// Returns the Unix timestamp in milliseconds when the event was recorded.
    #[must_use]
    pub const fn timestamp_ms(&self) -> u128 {
        self.timestamp_ms
    }

    /// Returns the severity level of this event.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// Returns the logical target (for example `apex.frame` or `apex.render`).
    #[must_use]
    pub const fn target(&self) -> &'a str {
        self.target
    }

    /// Returns the formatted message payload.
    #[must_use]
    pub const fn message(&self) -> fmt::Arguments<'a> {
        self.message
    }

    /// Returns the structured key-value fields attached to the record.
    #[must_use]
    pub const fn fields(&self) -> &'a [Field<'a>] {
        self.fields
    }

    /// Returns the active span breadcrumb path (empty when outside any span).
    #[must_use]
    pub const fn span_path(&self) -> &'a str {
        self.span_path
    }

    /// Returns the trace identifier (`0` when emitted outside any root span).
    #[must_use]
    pub const fn trace_id(&self) -> u64 {
        self.trace_id
    }

    /// Returns the source file where the event was emitted.
    #[must_use]
    pub const fn file(&self) -> &'a str {
        self.file
    }

    /// Returns the 1-based line number where the event was emitted.
    #[must_use]
    pub const fn line(&self) -> u32 {
        self.line
    }
}

/// Privacy-preserving summary of sensitive text (never prints raw user input, paths, or tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Redacted {
    byte_len: usize,
    fnv1a_hash: u64,
}

impl Redacted {
    /// Returns the original byte length of the redacted value.
    #[must_use]
    pub const fn byte_len(&self) -> usize {
        self.byte_len
    }

    /// Returns a deterministic 64-bit FNV-1a fingerprint for log correlation.
    #[must_use]
    pub const fn fingerprint(&self) -> u64 {
        self.fnv1a_hash
    }
}

impl fmt::Display for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[redacted len={} hash={:016x}]",
            self.byte_len, self.fnv1a_hash
        )
    }
}

/// Redacts sensitive strings (clipboard text, file paths, tokens, IME input) for safe logging.
///
/// The returned [`Redacted`] formats only byte length and a deterministic hash fingerprint.
#[must_use]
pub const fn redact(sensitive: &str) -> Redacted {
    let bytes = sensitive.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        index += 1;
    }
    Redacted {
        byte_len: bytes.len(),
        fnv1a_hash: hash,
    }
}
