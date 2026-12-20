//! P0 regression tests for `apex-log::span!` field preservation (no silent field discard).

extern crate apex as apex_base;
use std::sync::Arc;

use apex_base::log::{Config, Level, TestSink, span, with_scoped_sink};

#[test]
fn span_macro_preserves_and_emits_structured_fields_on_close() {
    let sink = Arc::new(TestSink::new());
    with_scoped_sink(
        Config::new().with_level(Level::Trace).with_spans(true),
        sink.clone(),
        || {
            let s = span!(
                Level::Info,
                "frame_sync",
                width = 1280_u32,
                height = 720_u32
            );
            assert!(s.is_enabled());
            assert_eq!(s.fields().len(), 2);
            assert_eq!(s.fields()[0], ("width", String::from("1280")));
            assert_eq!(s.fields()[1], ("height", String::from("720")));
            let _guard = s.enter();
        },
    );
    let entries = sink.snapshot();
    assert!(
        entries.iter().any(|entry| {
            entry.message() == "span.close"
                && entry
                    .fields()
                    .iter()
                    .any(|(k, v)| k == "width" && v == "1280")
                && entry
                    .fields()
                    .iter()
                    .any(|(k, v)| k == "height" && v == "720")
        }),
        "expected span.close with width & height fields, got: {entries:?}"
    );
}
