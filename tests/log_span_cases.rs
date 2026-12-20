//! Nested trace propagation, no-op spans, scoped sink restoration, and callsite caches.

extern crate apex as apex_base;
use apex_base::log::*;
use std::sync::Arc;

#[test]
fn nested_spans_and_scoped_sinks_restore_thread_context() {
    let sink = Arc::new(TestSink::new());
    let nested = Arc::new(TestSink::new());
    with_scoped_sink(
        Config::new().with_level(Level::Trace).with_spans(true),
        sink.clone(),
        || {
            let root = Span::with_trace_id(Level::Info, "root", "apex.test", 77, "test.rs", 1);
            assert_eq!(
                (
                    root.name(),
                    root.target(),
                    root.level(),
                    root.trace_id(),
                    root.is_enabled()
                ),
                ("root", "apex.test", Level::Info, 77, true)
            );
            let root_guard = root.enter();
            assert_eq!(current_trace_id(), 77);
            let child = Span::new(Level::Info, "child", "apex.test", "test.rs", 2);
            let child_guard = child.enter();
            assert_eq!(child.trace_id(), 77);
            assert_eq!(current_span_path(), "root>child");
            let callsite = Callsite::new(Level::Info, "apex.test", "test.rs", 3);
            assert_eq!(
                (
                    callsite.level(),
                    callsite.target(),
                    callsite.file(),
                    callsite.line()
                ),
                (Level::Info, "apex.test", "test.rs", 3)
            );
            assert!(callsite.is_enabled());
            assert!(callsite.is_enabled());
            with_scoped_sink(Config::new().with_level(Level::Off), nested.clone(), || {
                assert!(!callsite.is_enabled());
                assert!(!callsite.is_enabled());
            });
            assert!(callsite.is_enabled());
            dispatch_record(
                Level::Info,
                "apex.test",
                format_args!("event"),
                &[],
                "test.rs",
                3,
            );
            flush();
            drop(child_guard);
            drop(root_guard);
            assert_eq!(current_trace_id(), 0);
            assert_eq!(current_span_path(), "");
        },
    );
    assert!(sink.snapshot().iter().any(|e| e.message() == "span.close"));
    assert!(nested.snapshot().is_empty());
    with_scoped_sink(Config::new().with_level(Level::Off), sink, || {
        let span = Span::new(Level::Info, "disabled", "apex.test", "test.rs", 1);
        assert!(!span.is_enabled());
        assert_eq!(span.trace_id(), 0);
        let _guard = span.enter();
        assert_eq!(current_trace_id(), 0);
        assert!(
            !Span::with_trace_id(Level::Info, "disabled", "apex.test", 1, "test.rs", 1)
                .is_enabled()
        );
        assert!(!Callsite::new(Level::Off, "apex.test", "test.rs", 1).is_enabled());
    });
    assert_ne!(next_trace_id(), 0);
}
