//! Integration tests for `apex-log`: filtering, spans, cross-thread trace, sinks, redaction.

extern crate apex as apex_base;
use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use apex_base::log::{
    AsyncSink, Config, Field, FieldValue, Format, Level, LogError, Record, Sink, TestSink,
    current_span_path, current_trace_id, format_record, redact, with_scoped_sink,
};

#[test]
fn target_filter_uses_longest_prefix_and_blocks_disabled_calls() -> Result<(), Box<dyn Error>> {
    let sink = Arc::new(TestSink::new());
    let mut config = Config::new().with_level(Level::Warn);
    config.apply_directive_list("warn,apex.render=debug,apex.render.gpu=trace")?;

    let evaluated = AtomicBool::new(false);
    with_scoped_sink(config, Arc::clone(&sink) as Arc<dyn Sink>, || {
        apex_base::log::info!(target: "apex.layout", "filtered out: {}", {
            evaluated.store(true, Ordering::Relaxed);
            "never"
        });
        apex_base::log::debug!(target: "apex.render", draw_calls = 4u32, "render batch");
        apex_base::log::trace!(target: "apex.render.gpu", bytes = 256u64, "gpu upload");
        apex_base::log::warn!(target: "apex.frame", "frame skipped");
    });

    assert!(
        !evaluated.load(Ordering::Relaxed),
        "disabled log call must not evaluate formatting arguments"
    );

    let events = sink.snapshot();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].target(), "apex.render");
    assert_eq!(events[0].level(), Level::Debug);
    assert_eq!(events[0].field("draw_calls"), Some("4"));
    assert_eq!(events[1].target(), "apex.render.gpu");
    assert_eq!(events[1].level(), Level::Trace);
    assert_eq!(events[2].target(), "apex.frame");
    assert_eq!(events[2].level(), Level::Warn);
    Ok(())
}

#[test]
fn nested_spans_inherit_trace_id_and_propagate_across_threads() {
    let sink = Arc::new(TestSink::new());
    let config = Config::new().with_level(Level::Debug).with_spans(true);

    assert_eq!(
        current_trace_id(),
        0,
        "trace_id outside any root span must remain 0"
    );

    let captured_trace =
        with_scoped_sink(config.clone(), Arc::clone(&sink) as Arc<dyn Sink>, || {
            let frame_span = apex_base::log::span!(Level::Debug, "apex.frame", window_id = 1u64);
            let _frame_guard = frame_span.enter();
            let root_trace = current_trace_id();
            assert_ne!(root_trace, 0);

            {
                let layout_span = apex_base::log::span!(Level::Debug, "apex.layout");
                let _layout_guard = layout_span.enter();
                assert_eq!(current_trace_id(), root_trace);
                assert_eq!(current_span_path(), "apex.frame>apex.layout");
                apex_base::log::debug!(target: "apex.layout", dirty = 3usize, "computed layout");
            }

            assert_eq!(current_span_path(), "apex.frame");
            root_trace
        });

    let worker_sink = Arc::new(TestSink::new());
    let worker_sink_clone = Arc::clone(&worker_sink);
    let worker_config = config.clone();
    let handle = thread::spawn(move || {
        with_scoped_sink(
            worker_config,
            Arc::clone(&worker_sink_clone) as Arc<dyn Sink>,
            || {
                let task_span =
                    apex_base::log::span!(Level::Debug, "apex.task", trace_id = captured_trace);
                let _task_guard = task_span.enter();
                assert_eq!(current_trace_id(), captured_trace);
                apex_base::log::debug!(target: "apex.task", "worker completed");
            },
        );
    });
    assert!(handle.join().is_ok(), "worker thread must finish cleanly");

    let ui_events = sink.snapshot();
    assert!(
        ui_events
            .iter()
            .any(|ev| ev.target() == "apex.layout" && ev.trace_id() == captured_trace)
    );
    assert!(
        ui_events
            .iter()
            .any(|ev| ev.message() == "span.close" && ev.field("span_name") == Some("apex.layout"))
    );

    let worker_events = worker_sink.snapshot();
    assert!(
        worker_events
            .iter()
            .any(|ev| ev.target() == "apex.task" && ev.trace_id() == captured_trace)
    );
}

#[test]
fn formatting_supports_text_placeholders_json_escaping_and_redaction() {
    let secret = "sk-live-super-secret-token-12345";
    let masked = redact(secret);
    let rendered_secret = masked.to_string();
    assert!(!rendered_secret.contains("super-secret"));
    assert!(rendered_secret.contains(&format!("len={}", secret.len())));
    assert_eq!(masked, redact(secret));

    let fields = [
        Field::new("token", FieldValue::Display(&masked)),
        Field::new("quote", FieldValue::Str("a\"b\nc")),
    ];
    let record = Record::new(
        1_700_000_000_000,
        Level::Warn,
        "apex.platform",
        format_args!("fallback \"soft\""),
        &fields,
        "apex.frame>apex.render",
        42,
        "test.rs",
        10,
    );

    let text_cfg = Config::new().with_format(Format::Text);
    let text_line = format_record(&text_cfg, &record);
    assert!(
        text_line.contains("1700000000000 WARN apex.platform trace=2a [apex.frame>apex.render]")
    );
    assert!(text_line.contains("fallback \"soft\""));
    assert!(!text_line.contains("super-secret"));

    let json_cfg = Config::new().with_format(Format::Json);
    let json_line = format_record(&json_cfg, &record);
    assert!(json_line.contains("\"level\":\"WARN\""));
    assert!(json_line.contains("\"trace_id\":42"));
    assert!(json_line.contains("\"message\":\"fallback \\\"soft\\\"\""));
    assert!(json_line.contains("\"quote\":\"a\\\"b\\nc\""));
}

#[test]
fn async_sink_rejects_zero_capacity_and_counts_backpressure_drops() -> Result<(), Box<dyn Error>> {
    let sink = Arc::new(TestSink::new());
    let zero_res = AsyncSink::new(0, Arc::clone(&sink) as Arc<dyn Sink>);
    assert!(matches!(zero_res, Err(LogError::ZeroQueueCapacity)));

    struct SlowSink {
        inner: Arc<TestSink>,
    }
    impl Sink for SlowSink {
        fn write(&self, record: &Record<'_>) {
            thread::sleep(Duration::from_millis(5));
            self.inner.write(record);
        }
        fn flush(&self) {
            self.inner.flush();
        }
    }

    let slow = Arc::new(SlowSink {
        inner: Arc::clone(&sink),
    });
    let async_sink = Arc::new(AsyncSink::new(2, slow)?);
    let cfg = Config::new().with_level(Level::Info);

    with_scoped_sink(cfg, Arc::clone(&async_sink) as Arc<dyn Sink>, || {
        for idx in 0..32u32 {
            apex_base::log::info!(target: "apex.test", seq = idx, "burst event");
        }
        async_sink.flush();
    });

    let delivered = sink.snapshot().len() as u64;
    let dropped = async_sink.dropped_count();
    assert_eq!(delivered + dropped, 32);
    assert!(delivered >= 1);
    Ok(())
}

#[test]
fn disabled_callsite_stays_fast_in_hot_loop() {
    let config = Config::new().with_level(Level::Warn);
    let sink = Arc::new(TestSink::new());
    let start = Instant::now();
    with_scoped_sink(config, sink, || {
        for index in 0..50_000u32 {
            apex_base::log::trace!(target: "apex.hot", step = index, "ignored");
        }
    });
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "disabled hot path should stay near-zero overhead"
    );
}
