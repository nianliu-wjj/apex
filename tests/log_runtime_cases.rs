//! Global logger initialization, epoch invalidation, disabled dispatch, and errors.

extern crate apex as apex_base;
use apex_base::log::*;
use std::sync::Arc;

#[test]
fn global_initialization_filter_changes_and_every_error_format() -> Result<(), LogError> {
    let sink = Arc::new(TestSink::new());
    init_with_sink(Config::new().with_level(Level::Trace), sink.clone())?;
    assert_eq!(init(Config::new()), Err(LogError::AlreadyInitialized));
    assert!(init_from_env_with_prefix("APEX_LOG_UNDEFINED_TEST_PREFIX").is_err());
    assert!(init_from_env().is_err());
    let callsite = Callsite::new(Level::Info, "apex.test", "test.rs", 1);
    assert!(enabled(Level::Info));
    assert!(!enabled(Level::Off));
    assert!(callsite.is_enabled());
    assert!(callsite.is_enabled());
    set_max_level(Level::Off);
    assert!(!callsite.is_enabled());
    dispatch_record(
        Level::Info,
        "apex.test",
        format_args!("discard"),
        &[],
        "test.rs",
        1,
    );
    assert!(sink.snapshot().is_empty());
    set_max_level(Level::Info);
    assert!(callsite.is_enabled());
    apex_base::log::info!(target: "apex.test", "message");
    flush();
    assert_eq!(sink.snapshot().len(), 1);
    assert_eq!(sink_error_count(), 0);
    for error in [
        LogError::AlreadyInitialized,
        LogError::InvalidLevel("bad".into()),
        LogError::InvalidFormat("bad".into()),
        LogError::InvalidDirective("bad".into()),
        LogError::ZeroQueueCapacity,
    ] {
        assert!(!error.to_string().is_empty());
    }
    Ok(())
}
