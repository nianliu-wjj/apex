//! Log sinks, formatting, test capture, and bounded asynchronous dispatch.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::io::{BufWriter, Stderr, Write as _};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::log::config::{Config, Format};
use crate::log::error::LogError;
use crate::log::level::Level;
use crate::log::record::Record;

thread_local! {
    static FORMAT_BUFFER: RefCell<String> = RefCell::new(String::with_capacity(256));
}

/// Output destination for formatted log records.
pub trait Sink: Send + Sync {
    /// Writes a single log record. Implementations must never panic on I/O failures.
    fn write(&self, record: &Record<'_>);

    /// Flushes any buffered output.
    fn flush(&self);
}

/// Default buffered `stderr` sink with thread-local pre-formatting and non-panicking failure accounting.
#[derive(Debug)]
pub struct StderrSink {
    writer: Mutex<BufWriter<Stderr>>,
    config: Mutex<Config>,
    error_count: AtomicU64,
    warned_failure: AtomicBool,
}

impl StderrSink {
    /// Creates a new buffered `stderr` sink using the provided formatting configuration.
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            writer: Mutex::new(BufWriter::with_capacity(8 * 1024, std::io::stderr())),
            config: Mutex::new(config),
            error_count: AtomicU64::new(0),
            warned_failure: AtomicBool::new(false),
        }
    }

    /// Returns the number of write/flush errors encountered without panicking.
    #[must_use]
    pub fn error_count(&self) -> u64 {
        self.error_count.load(Ordering::Relaxed)
    }

    /// Updates formatting configuration dynamically.
    pub fn set_config(&self, config: Config) {
        if let Ok(mut guard) = self.config.lock() {
            *guard = config;
        }
    }
}

impl Sink for StderrSink {
    fn write(&self, record: &Record<'_>) {
        let cfg = match self.config.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => {
                self.error_count.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };

        FORMAT_BUFFER.with(|cell| {
            let mut buf = cell.borrow_mut();
            buf.clear();
            format_record_into(&cfg, record, &mut buf);
            buf.push('\n');

            if let Ok(mut writer) = self.writer.lock() {
                if writer.write_all(buf.as_bytes()).is_err() {
                    self.error_count.fetch_add(1, Ordering::Relaxed);
                    if !self.warned_failure.swap(true, Ordering::Relaxed) {
                        let _ = std::io::stderr()
                            .write_all(b"[apex-log] stderr write failed; suppressing repeats\n");
                    }
                }
            } else {
                self.error_count.fetch_add(1, Ordering::Relaxed);
            }
        });
    }

    fn flush(&self) {
        if let Ok(mut writer) = self.writer.lock() {
            if writer.flush().is_err() {
                self.error_count.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            self.error_count.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Owned snapshot of a log event recorded by [`TestSink`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedEvent {
    timestamp_ms: u128,
    level: Level,
    target: String,
    message: String,
    fields: Vec<(String, String)>,
    span_path: String,
    trace_id: u64,
    file: String,
    line: u32,
}

impl CapturedEvent {
    /// Returns the Unix timestamp in milliseconds.
    #[must_use]
    pub const fn timestamp_ms(&self) -> u128 {
        self.timestamp_ms
    }

    /// Returns the event severity level.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// Returns the event target.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Returns the rendered message text.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns captured `(key, formatted_value)` field pairs.
    #[must_use]
    pub fn fields(&self) -> &[(String, String)] {
        &self.fields
    }

    /// Returns the active span breadcrumb path.
    #[must_use]
    pub fn span_path(&self) -> &str {
        &self.span_path
    }

    /// Returns the captured `trace_id`.
    #[must_use]
    pub const fn trace_id(&self) -> u64 {
        self.trace_id
    }

    /// Returns the source file path.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Returns the source line number.
    #[must_use]
    pub const fn line(&self) -> u32 {
        self.line
    }

    /// Finds the first captured field value matching `key`.
    #[must_use]
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// In-memory thread-safe sink designed for deterministic unit and headless frame tests.
#[derive(Debug, Default)]
pub struct TestSink {
    events: Mutex<Vec<CapturedEvent>>,
}

impl TestSink {
    /// Creates an empty [`TestSink`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a cloned snapshot of all captured events.
    #[must_use]
    pub fn snapshot(&self) -> Vec<CapturedEvent> {
        match self.events.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => Vec::new(),
        }
    }

    /// Clears all captured events.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.events.lock() {
            guard.clear();
        }
    }
}

impl Sink for TestSink {
    fn write(&self, record: &Record<'_>) {
        let mut fields = Vec::with_capacity(record.fields().len());
        for field in record.fields() {
            fields.push((field.key().to_owned(), field.value().to_string()));
        }
        let captured = CapturedEvent {
            timestamp_ms: record.timestamp_ms(),
            level: record.level(),
            target: record.target().to_owned(),
            message: format!("{}", record.message()),
            fields,
            span_path: record.span_path().to_owned(),
            trace_id: record.trace_id(),
            file: record.file().to_owned(),
            line: record.line(),
        };
        if let Ok(mut guard) = self.events.lock() {
            guard.push(captured);
        }
    }

    fn flush(&self) {}
}

enum AsyncCommand {
    Event(CapturedEvent),
    Flush(mpsc::SyncSender<()>),
    Shutdown,
}

/// Bounded-queue asynchronous sink that offloads I/O from the UI thread without unbounded growth.
///
/// When the queue reaches capacity, new events are dropped and counted rather than blocking UI work.
#[derive(Debug)]
pub struct AsyncSink {
    sender: Mutex<Option<SyncSender<AsyncCommand>>>,
    dropped_count: Arc<AtomicU64>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl AsyncSink {
    /// Spawns a background writer thread backed by a bounded queue of `capacity` entries.
    ///
    /// # Errors
    /// Returns [`LogError::ZeroQueueCapacity`] when `capacity == 0`.
    pub fn new(capacity: usize, downstream: Arc<dyn Sink>) -> Result<Self, LogError> {
        if capacity == 0 {
            return Err(LogError::ZeroQueueCapacity);
        }
        let (tx, rx) = mpsc::sync_channel::<AsyncCommand>(capacity);
        let worker = thread::Builder::new()
            .name(String::from("apex-log-async"))
            .spawn(move || {
                while let Ok(command) = rx.recv() {
                    match command {
                        AsyncCommand::Event(ev) => {
                            let fields: Vec<crate::log::record::Field<'_>> = ev
                                .fields()
                                .iter()
                                .map(|(k, v)| {
                                    crate::log::record::Field::new(
                                        k.as_str(),
                                        crate::log::record::FieldValue::Str(v.as_str()),
                                    )
                                })
                                .collect();
                            downstream.write(&Record::new(
                                ev.timestamp_ms(),
                                ev.level(),
                                ev.target(),
                                format_args!("{}", ev.message()),
                                &fields,
                                ev.span_path(),
                                ev.trace_id(),
                                ev.file(),
                                ev.line(),
                            ));
                        }
                        AsyncCommand::Flush(ack) => {
                            downstream.flush();
                            let _ = ack.send(());
                        }
                        AsyncCommand::Shutdown => {
                            downstream.flush();
                            break;
                        }
                    }
                }
            })
            .ok();

        Ok(Self {
            sender: Mutex::new(Some(tx)),
            dropped_count: Arc::new(AtomicU64::new(0)),
            worker: Mutex::new(worker),
        })
    }

    /// Returns the number of events dropped due to queue saturation or shutdown.
    #[must_use]
    pub fn dropped_count(&self) -> u64 {
        self.dropped_count.load(Ordering::Relaxed)
    }
}

impl Sink for AsyncSink {
    fn write(&self, record: &Record<'_>) {
        let mut fields = Vec::with_capacity(record.fields().len());
        for field in record.fields() {
            fields.push((field.key().to_owned(), field.value().to_string()));
        }
        let owned = CapturedEvent {
            timestamp_ms: record.timestamp_ms(),
            level: record.level(),
            target: record.target().to_owned(),
            message: format!("{}", record.message()),
            fields,
            span_path: record.span_path().to_owned(),
            trace_id: record.trace_id(),
            file: record.file().to_owned(),
            line: record.line(),
        };
        let sender = match self.sender.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => {
                self.dropped_count.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        if let Some(tx) = sender {
            if let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) =
                tx.try_send(AsyncCommand::Event(owned))
            {
                self.dropped_count.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            self.dropped_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn flush(&self) {
        let sender = match self.sender.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => return,
        };
        if let Some(tx) = sender {
            let (ack_tx, ack_rx) = mpsc::sync_channel(1);
            if tx.send(AsyncCommand::Flush(ack_tx)).is_ok() {
                let _ = ack_rx.recv();
            }
        }
    }
}

impl Drop for AsyncSink {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.sender.lock()
            && let Some(tx) = guard.take()
        {
            let _ = tx.send(AsyncCommand::Shutdown);
        }
        if let Ok(mut guard) = self.worker.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
    }
}

/// Formats a [`Record`] into a newly allocated [`String`] according to `config`.
#[must_use]
pub fn format_record(config: &Config, record: &Record<'_>) -> String {
    let mut out = String::with_capacity(128);
    format_record_into(config, record, &mut out);
    out
}

pub(crate) fn format_record_into(config: &Config, record: &Record<'_>, out: &mut String) {
    match config.format() {
        Format::Text => format_text(config, record, out),
        Format::Json => format_json(record, out),
    }
}

fn format_text(config: &Config, record: &Record<'_>, out: &mut String) {
    let mut rest = config.template();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            out.push_str(&rest[open..]);
            return;
        };
        let placeholder = &after_open[..close];
        match placeholder {
            "t" => {
                let _ = write!(out, "{}", record.timestamp_ms());
            }
            "l" => {
                if config.color() {
                    out.push_str(record.level().ansi_color());
                    out.push_str(record.level().as_str());
                    out.push_str("\x1b[0m");
                } else {
                    out.push_str(record.level().as_str());
                }
            }
            "target" => out.push_str(record.target()),
            "trace" => {
                if record.trace_id() == 0 {
                    out.push('-');
                } else {
                    let _ = write!(out, "trace={:x}", record.trace_id());
                }
            }
            "span" => {
                if record.span_path().is_empty() {
                    out.push('-');
                } else {
                    out.push('[');
                    out.push_str(record.span_path());
                    out.push(']');
                }
            }
            "m" => {
                let _ = write!(out, "{}", record.message());
                for field in record.fields() {
                    out.push(' ');
                    out.push_str(field.key());
                    out.push('=');
                    let _ = write!(out, "{}", field.value());
                }
            }
            unknown => {
                out.push('{');
                out.push_str(unknown);
                out.push('}');
            }
        }
        rest = &after_open[close + 1..];
    }
    out.push_str(rest);
}

fn format_json(record: &Record<'_>, out: &mut String) {
    out.push('{');
    let _ = write!(out, "\"ts_ms\":{},", record.timestamp_ms());
    out.push_str("\"level\":\"");
    out.push_str(record.level().as_str());
    out.push_str("\",\"target\":\"");
    push_json_escaped(record.target(), out);
    out.push_str("\",\"trace_id\":");
    let _ = write!(out, "{}", record.trace_id());
    if !record.span_path().is_empty() {
        out.push_str(",\"span\":\"");
        push_json_escaped(record.span_path(), out);
        out.push('"');
    }
    out.push_str(",\"message\":\"");
    let message = format!("{}", record.message());
    push_json_escaped(&message, out);
    out.push('"');
    if !record.fields().is_empty() {
        out.push_str(",\"fields\":{");
        for (idx, field) in record.fields().iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('"');
            push_json_escaped(field.key(), out);
            out.push_str("\":\"");
            let value = field.value().to_string();
            push_json_escaped(&value, out);
            out.push('"');
        }
        out.push('}');
    }
    out.push('}');
}

fn push_json_escaped(input: &str, out: &mut String) {
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

/// 按字节大小自动滚动归档的文件日志 Sink（对齐 `docs/REFERENCE-NOTES.md` 日志库升级项）。
///
/// 写入超过 `max_bytes` 时自动轮转：`base.log` → `base.log.1` → … → `base.log.{max_files}`；
/// 任何 I/O 错误均安全累计到 `error_count` 绝不 panic。
#[derive(Debug)]
pub struct RollingFileSink {
    base_path: std::path::PathBuf,
    max_bytes: u64,
    max_files: usize,
    config: Mutex<Config>,
    state: Mutex<Option<(std::fs::File, u64)>>,
    error_count: AtomicU64,
}

impl RollingFileSink {
    /// 创建按大小轮转的文件日志 Sink。
    ///
    /// # Errors
    /// 当目标文件无法创建或打开时返回 [`std::io::Error`]。
    pub fn new(
        base_path: impl Into<std::path::PathBuf>,
        max_bytes: u64,
        max_files: usize,
        config: Config,
    ) -> std::io::Result<Self> {
        let base_path = base_path.into();
        if let Some(parent) = base_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&base_path)?;
        let current_len = file.metadata().map_or(0, |m| m.len());
        Ok(Self {
            base_path,
            max_bytes: max_bytes.max(1024),
            max_files: max_files.max(1),
            config: Mutex::new(config),
            state: Mutex::new(Some((file, current_len))),
            error_count: AtomicU64::new(0),
        })
    }

    /// 累计发生的 I/O 错误次数。
    #[must_use]
    pub fn error_count(&self) -> u64 {
        self.error_count.load(Ordering::Relaxed)
    }

    fn rotate(&self, guard: &mut Option<(std::fs::File, u64)>) {
        // 先关闭当前文件句柄再重命名（Windows 上重命名已打开文件会失败）。
        let _ = guard.take();
        for idx in (1..self.max_files).rev() {
            let src = rotated_path(&self.base_path, idx);
            let dst = rotated_path(&self.base_path, idx + 1);
            if src.exists() {
                let _ = std::fs::rename(&src, &dst);
            }
        }
        if self.base_path.exists() {
            let _ = std::fs::rename(&self.base_path, rotated_path(&self.base_path, 1));
        }
        match std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.base_path)
        {
            Ok(file) => *guard = Some((file, 0)),
            Err(_) => {
                self.error_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

fn rotated_path(base: &std::path::Path, index: usize) -> std::path::PathBuf {
    let mut os = base.as_os_str().to_os_string();
    os.push(format!(".{index}"));
    std::path::PathBuf::from(os)
}

impl Sink for RollingFileSink {
    fn write(&self, record: &Record<'_>) {
        let cfg = self.config.lock().map(|g| g.clone()).unwrap_or_default();
        let line = format!("{}\n", format_record(&cfg, record));
        let Ok(mut guard) = self.state.lock() else {
            self.error_count.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let needs_rotate = guard
            .as_ref()
            .is_some_and(|(_, len)| len.saturating_add(line.len() as u64) > self.max_bytes);
        if needs_rotate {
            self.rotate(&mut guard);
        }
        if let Some((file, len)) = guard.as_mut() {
            if file.write_all(line.as_bytes()).is_ok() {
                *len = len.saturating_add(line.len() as u64);
            } else {
                self.error_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut guard) = self.state.lock()
            && let Some((file, _)) = guard.as_mut()
            && file.flush().is_err()
        {
            self.error_count.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
#[path = "sink_tests.rs"]
mod tests;
