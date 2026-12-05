//! IPC exact wire framing, truncated reads, custom caps, statuses, and stderr ring retention.
use apex_app::*;
use std::io::{self, Cursor};

#[test]
fn frames_and_statuses_handle_empty_payloads_and_protocol_errors() -> io::Result<()> {
    for status in [IpcStatus::Ok, IpcStatus::Stale, IpcStatus::Nothing] {
        assert_eq!(IpcStatus::from_tag(status.tag()), Some(status));
    }
    assert_eq!(IpcStatus::from_tag(255), None);
    let mut wire = Vec::new();
    write_frame(&mut wire, 9, UNASKED, b"abc")?;
    for length in 0..wire.len() {
        assert!(read_frame_capped(&mut Cursor::new(&wire[..length]), 3).is_err());
    }
    assert!(read_frame_capped(&mut Cursor::new(&wire), 2).is_err());
    let frame = read_frame_capped(&mut Cursor::new(&wire), usize::MAX)?;
    assert_eq!(
        (
            frame.tag(),
            frame.req_id(),
            frame.payload(),
            frame.is_unasked()
        ),
        (9, 0, &b"abc"[..], true)
    );
    assert_eq!(frame.into_payload(), b"abc");
    check_reply(9, 9)?;
    assert!(check_reply(9, 10).is_err());
    let mut relay = StderrRelay::new(0);
    relay.ingest("first\r\n\nsecond\n");
    assert_eq!(relay.lines(), vec!["second"]);
    Ok(())
}
