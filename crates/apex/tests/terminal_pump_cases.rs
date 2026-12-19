//! Queue saturation, zero budget fairness, empty ticks, and spawn failure.
use apex::terminal::{PipeSession, TerminalModel, TerminalPump};
use std::time::Duration;

#[test]
fn queue_budget_and_backpressure_are_bounded() {
    let mut model = TerminalModel::new(1, 10, 0);
    let mut pump = TerminalPump::new(3);
    assert!(pump.push_bytes(b""));
    assert!(pump.push_bytes(b"a"));
    assert!(pump.push_bytes(b"bc"));
    assert!(!pump.push_bytes(b"d"));
    assert_eq!(pump.dropped_chunks(), 1);
    let first = pump.pump(&mut model, Duration::ZERO);
    assert_eq!(
        (
            first.chunks_processed(),
            first.bytes_processed(),
            first.remaining_chunks()
        ),
        (1, 1, 1)
    );
    assert!(pump.has_pending());
    let last = pump.pump(&mut model, Duration::from_secs(1));
    assert_eq!(
        (
            last.chunks_processed(),
            last.bytes_processed(),
            last.remaining_chunks()
        ),
        (1, 2, 0)
    );
    assert!(!pump.has_pending());
    assert_eq!(pump.pump(&mut model, Duration::ZERO).bytes_processed(), 0);
    let mut minimum = TerminalPump::new(0);
    assert!(minimum.push_bytes(b"a"));
    assert!(!minimum.push_bytes(b"b"));
    assert!(PipeSession::spawn("apex-nonexistent-command-for-tests", &[], 1).is_err());
}

#[test]
fn pipe_session_reads_process_output_and_reaps_exit() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    let mut session = PipeSession::spawn("cmd.exe", &["/D", "/C", "echo PIPE_OUTPUT"], 4096)?;
    #[cfg(not(windows))]
    let mut session = PipeSession::spawn("sh", &["-c", "printf PIPE_OUTPUT"], 4096)?;
    let _ = session.write_input(b"");
    let mut model = TerminalModel::new(5, 80, 0);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        session.drain_into(&mut model, Duration::from_millis(10));
        if model.active_grid().search("PIPE_OUTPUT", true).len() == 1 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "child output timed out"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    while session.try_wait()?.is_none() {
        assert!(std::time::Instant::now() < deadline, "child exit timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
