//! Queue saturation, zero budget fairness, empty ticks, and spawn failure.
use apex_terminal::{PipeSession, TerminalModel, TerminalPump};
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
