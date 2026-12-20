//! Sink capture metadata, custom formatting, JSON escaping, and asynchronous flush.

extern crate apex as apex_base;
use apex_base::log::*;
use std::sync::Arc;

#[test]
fn sinks_capture_and_format_all_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let fields = [
        Field::new("quoted", FieldValue::Str("a\"b\n\t\\c")),
        Field::new("flag", FieldValue::Bool(false)),
        Field::new("number", FieldValue::Float(f64::NAN)),
    ];
    let record = Record::new(
        123,
        Level::Warn,
        "apex.test",
        format_args!("message"),
        &fields,
        "root",
        42,
        "test.rs",
        8,
    );
    let sink = Arc::new(TestSink::new());
    sink.write(&record);
    sink.flush();
    let event = sink.snapshot()[0].clone();
    assert_eq!(
        (
            event.timestamp_ms(),
            event.level(),
            event.target(),
            event.message(),
            event.span_path(),
            event.trace_id(),
            event.file(),
            event.line()
        ),
        (
            123,
            Level::Warn,
            "apex.test",
            "message",
            "root",
            42,
            "test.rs",
            8
        )
    );
    assert_eq!(event.fields().len(), 3);
    assert_eq!(event.field("flag"), Some("false"));
    assert_eq!(event.field("missing"), None);
    let json = format_record(&Config::new().with_format(Format::Json), &record);
    assert!(json.contains("a\\\"b\\n\\t\\\\c"));
    let text = format_record(
        &Config::new()
            .with_color(true)
            .with_spans(true)
            .with_template("{t}|{l}|{target}|{trace}|{span}|{m}|{unknown}"),
        &record,
    );
    assert!(text.contains("apex.test"));
    assert!(text.contains("root"));
    assert!(text.contains("message"));
    sink.clear();
    assert!(sink.snapshot().is_empty());
    assert!(AsyncSink::new(0, sink.clone()).is_err());
    let async_sink = AsyncSink::new(1, sink.clone())?;
    async_sink.write(&record);
    async_sink.flush();
    assert_eq!(sink.snapshot().len(), 1);
    assert_eq!(async_sink.dropped_count(), 0);
    let stderr = StderrSink::new(Config::new());
    stderr.set_config(Config::new().with_template("{m}"));
    stderr.flush();
    assert_eq!(stderr.error_count(), 0);
    Ok(())
}
