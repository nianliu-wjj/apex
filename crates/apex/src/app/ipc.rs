//! Fixed-header binary IPC framing protocol for isolated out-of-process workers
//! (`docs/IMPLEMENTATION.md` §19.5).
//!
//! Wire layout:
//! ```text
//! +--------+------+---------+------------------+
//! | u32 LE | u8   | u64 LE  | payload (len)    |
//! | length | tag  | req_id  | opaque bytes     |
//! +--------+------+---------+------------------+
//! ```

use std::collections::VecDeque;
use std::io::{self, Read, Write};

/// Hard payload upper bound (64 MiB), enforced *before* allocating receive buffers.
pub const MAX_FRAME: usize = 64 * 1024 * 1024;

/// Reserved request ID (`0`) identifying unsolicited worker push events multiplexed on the stream.
pub const UNASKED: u64 = 0;

/// Standard response status tags allowing the UI to ignore stale or no-op replies silently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcStatus {
    /// Reply completed normally with valid payload.
    Ok,
    /// Request targeted an outdated document/tile generation; UI may ignore without error.
    Stale,
    /// Operation produced no observable change; UI may ignore without error.
    Nothing,
}

impl IpcStatus {
    /// Wire tag byte corresponding to this status.
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Ok => 1,
            Self::Stale => 2,
            Self::Nothing => 3,
        }
    }

    /// Decodes a wire tag byte into [`IpcStatus`], if it matches a built-in status tag.
    #[must_use]
    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::Ok),
            2 => Some(Self::Stale),
            3 => Some(Self::Nothing),
            _ => None,
        }
    }
}

/// Decoded binary IPC frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcFrame {
    tag: u8,
    req_id: u64,
    payload: Vec<u8>,
}

impl IpcFrame {
    /// Frame tag byte (application opcode or [`IpcStatus::tag`]).
    #[must_use]
    pub const fn tag(&self) -> u8 {
        self.tag
    }

    /// Monotonic request ID (`UNASKED` / `0` for unsolicited worker pushes).
    #[must_use]
    pub const fn req_id(&self) -> u64 {
        self.req_id
    }

    /// Returns `true` when this frame is an unsolicited worker event (`req_id == UNASKED`).
    #[must_use]
    pub const fn is_unasked(&self) -> bool {
        self.req_id == UNASKED
    }

    /// Raw frame payload bytes.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// Consumes the frame and returns its owned payload buffer.
    #[must_use]
    pub fn into_payload(self) -> Vec<u8> {
        self.payload
    }
}

/// Writes one binary frame (`u32 LE len + u8 tag + u64 LE req_id + payload`) and flushes `out`.
///
/// # Errors
/// Returns [`io::ErrorKind::InvalidInput`] if `payload.len() > MAX_FRAME`, or underlying I/O errors.
pub fn write_frame(out: &mut impl Write, tag: u8, id: u64, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "IPC payload {} bytes exceeds MAX_FRAME ({MAX_FRAME})",
                payload.len()
            ),
        ));
    }
    let len = u32::try_from(payload.len()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "IPC payload length overflows u32",
        )
    })?;
    out.write_all(&len.to_le_bytes())?;
    out.write_all(&[tag])?;
    out.write_all(&id.to_le_bytes())?;
    out.write_all(payload)?;
    out.flush()
}

/// Reads one binary frame from `input`, enforcing `max_frame.min(MAX_FRAME)` **before** allocating.
///
/// # Errors
/// Returns [`io::ErrorKind::InvalidData`] when the declared frame length exceeds the cap,
/// or underlying I/O errors (including `UnexpectedEof`).
pub fn read_frame_capped(input: &mut impl Read, max_frame: usize) -> io::Result<IpcFrame> {
    let mut header = [0u8; 13];
    input.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let cap = max_frame.min(MAX_FRAME);
    // 先校验长度再分配内存，防止损坏或恶意 worker 触发主进程 OOM。
    if len > cap {
        #[cfg(feature = "logging")]
        apex::log::warn!(
            target: "apex::app::ipc",
            declared_len = len,
            cap = cap,
            "rejected oversized IPC frame before allocation"
        );
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("IPC frame length {len} exceeds cap {cap}"),
        ));
    }
    let tag = header[4];
    let req_id = u64::from_le_bytes([
        header[5], header[6], header[7], header[8], header[9], header[10], header[11], header[12],
    ]);
    let mut payload = vec![0u8; len];
    input.read_exact(&mut payload)?;
    Ok(IpcFrame {
        tag,
        req_id,
        payload,
    })
}

/// Verifies strict request/reply pairing (`docs/IMPLEMENTATION.md` §19.5).
///
/// A mismatched reply ID indicates protocol desynchronization and signals the host to terminate
/// and restart the worker process.
///
/// # Errors
/// Returns [`io::ErrorKind::InvalidData`] when `asked != got`.
pub fn check_reply(asked: u64, got: u64) -> io::Result<()> {
    if asked == got {
        Ok(())
    } else {
        #[cfg(feature = "logging")]
        apex::log::error!(
            target: "apex::app::ipc",
            asked = asked,
            got = got,
            "IPC reply ID mismatch; pairing broken"
        );
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("IPC reply pairing broken: asked {asked}, got {got}"),
        ))
    }
}

/// Bounded ring-buffer relay capturing the most recent stderr lines from an isolated worker process.
#[derive(Debug, Clone)]
pub struct StderrRelay {
    capacity: usize,
    lines: VecDeque<String>,
}

impl StderrRelay {
    /// Creates a stderr diagnostic relay retaining at most `capacity` recent lines.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            lines: VecDeque::with_capacity(cap),
        }
    }

    /// Appends one or more newline-separated stderr lines, evicting the oldest beyond capacity.
    pub fn ingest(&mut self, chunk: &str) {
        for raw in chunk.lines() {
            let line = raw.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if self.lines.len() >= self.capacity {
                self.lines.pop_front();
            }
            self.lines.push_back(line.to_owned());
        }
    }

    /// Returns a contiguous snapshot of retained diagnostic lines from oldest to newest.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }
}
