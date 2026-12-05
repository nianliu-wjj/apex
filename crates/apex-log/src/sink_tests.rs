use super::*;

#[test]
fn poisoned_stderr_locks_are_counted_without_panicking() {
    let record = Record::new(
        0,
        Level::Warn,
        "test",
        format_args!("message"),
        &[],
        "",
        0,
        "test",
        1,
    );
    let config_poisoned = Arc::new(StderrSink::new(Config::new()));
    let sink = config_poisoned.clone();
    assert!(
        thread::spawn(move || {
            let guard = sink.config.lock().ok();
            assert!(
                guard.as_ref().is_some_and(|config| config.color()),
                "intentional mutex poison"
            );
        })
        .join()
        .is_err()
    );
    config_poisoned.set_config(Config::new());
    config_poisoned.write(&record);
    assert_eq!(config_poisoned.error_count(), 1);
    let writer_poisoned = Arc::new(StderrSink::new(Config::new()));
    let sink = writer_poisoned.clone();
    assert!(
        thread::spawn(move || {
            let guard = sink.writer.lock().ok();
            assert!(guard.is_none(), "intentional mutex poison");
        })
        .join()
        .is_err()
    );
    writer_poisoned.write(&record);
    writer_poisoned.flush();
    assert_eq!(writer_poisoned.error_count(), 2);
}

#[test]
fn poisoned_capture_and_closed_async_sinks_do_not_panic() -> Result<(), LogError> {
    let record = Record::new(
        0,
        Level::Warn,
        "test",
        format_args!("message"),
        &[],
        "",
        0,
        "test",
        1,
    );
    let capture = Arc::new(TestSink::new());
    let sink = capture.clone();
    assert!(
        thread::spawn(move || {
            let guard = sink.events.lock().ok();
            assert!(guard.is_none(), "intentional mutex poison");
        })
        .join()
        .is_err()
    );
    capture.write(&record);
    capture.clear();
    assert!(capture.snapshot().is_empty());
    let async_sink = AsyncSink::new(1, Arc::new(TestSink::new()))?;
    if let Ok(mut sender) = async_sink.sender.lock() {
        sender.take();
    }
    async_sink.write(&record);
    async_sink.flush();
    assert_eq!(async_sink.dropped_count(), 1);
    let async_poisoned = Arc::new(AsyncSink::new(1, Arc::new(TestSink::new()))?);
    let sink = async_poisoned.clone();
    assert!(
        thread::spawn(move || {
            if let Ok(mut sender) = sink.sender.lock() {
                sender.take();
                assert!(sender.is_some(), "intentional mutex poison");
            }
        })
        .join()
        .is_err()
    );
    async_poisoned.write(&record);
    async_poisoned.flush();
    assert_eq!(async_poisoned.dropped_count(), 1);
    Ok(())
}
