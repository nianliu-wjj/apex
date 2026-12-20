//! IPC exact wire framing, truncated reads, custom caps, statuses, and stderr ring retention.
use apex::app::*;
use std::io::{self, Cursor, Write};

#[test]
fn hard_frame_limits_reject_oversized_input_and_output_before_payload_io() {
    let payload = vec![0; MAX_FRAME + 1];
    let mut wire = Vec::new();
    let error = write_frame(&mut wire, 1, 9, &payload).err();
    assert_eq!(
        error.as_ref().map(io::Error::kind),
        Some(io::ErrorKind::InvalidInput)
    );
    assert!(error.is_some_and(|error| error.to_string().contains("exceeds MAX_FRAME")));
    assert!(wire.is_empty());
    let mut header = [0; 13];
    header[..4].copy_from_slice(&((MAX_FRAME + 1) as u32).to_le_bytes());
    let mut input = Cursor::new(header);
    let error = read_frame_capped(&mut input, usize::MAX).err();
    assert_eq!(
        error.as_ref().map(io::Error::kind),
        Some(io::ErrorKind::InvalidData)
    );
    assert_eq!(input.position(), 13);
}

struct FailingWriter {
    fail_at: usize,
    writes: usize,
    flushed: bool,
}

impl Write for FailingWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.writes == self.fail_at {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "worker disconnected",
            ));
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.flushed = true;
        Err(io::Error::other("flush failed"))
    }
}

#[test]
fn outgoing_frames_propagate_errors_from_every_wire_part_and_flush() {
    for fail_at in 1..=4 {
        let mut writer = FailingWriter {
            fail_at,
            writes: 0,
            flushed: false,
        };
        let error = write_frame(&mut writer, 1, 9, b"payload").err();
        assert_eq!(
            error.as_ref().map(io::Error::kind),
            Some(io::ErrorKind::BrokenPipe)
        );
        assert_eq!(writer.writes, fail_at);
        assert!(!writer.flushed);
    }
    let mut writer = FailingWriter {
        fail_at: 5,
        writes: 0,
        flushed: false,
    };
    let error = write_frame(&mut writer, 1, 9, b"payload").err();
    assert_eq!(
        error.as_ref().map(io::Error::kind),
        Some(io::ErrorKind::Other)
    );
    assert_eq!(writer.writes, 4);
    assert!(writer.flushed);
}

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
