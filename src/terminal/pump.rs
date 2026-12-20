//! Bounded terminal output pump (backpressure + per-frame time budget) and piped process session.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::terminal::parser::TerminalModel;

/// Statistics reported by one budgeted [`TerminalPump::pump`] tick.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PumpStats {
    chunks_processed: usize,
    bytes_processed: usize,
    remaining_chunks: usize,
}

impl PumpStats {
    /// Number of queued byte chunks fed to the terminal model during this tick.
    #[must_use]
    pub const fn chunks_processed(self) -> usize {
        self.chunks_processed
    }

    /// Total bytes parsed during this tick.
    #[must_use]
    pub const fn bytes_processed(self) -> usize {
        self.bytes_processed
    }

    /// Remaining chunks still queued for subsequent frames.
    #[must_use]
    pub const fn remaining_chunks(self) -> usize {
        self.remaining_chunks
    }
}

/// Bounded output queue feeding a [`TerminalModel`] within a strict per-frame time budget
/// (`docs/APEX.md` §4.4: prevents burst PTY output from starving UI input).
#[derive(Debug)]
pub struct TerminalPump {
    max_bytes: usize,
    queued_bytes: usize,
    queue: VecDeque<Vec<u8>>,
    dropped_chunks: u64,
}

impl TerminalPump {
    /// Creates a bounded output pump holding at most `max_bytes` queued bytes.
    #[must_use]
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: max_bytes.max(1),
            queued_bytes: 0,
            queue: VecDeque::new(),
            dropped_chunks: 0,
        }
    }

    /// Enqueues a byte slice under backpressure; returns `false` and increments `dropped_chunks`
    /// if accepting `chunk` would exceed `max_bytes`.
    pub fn push_bytes(&mut self, chunk: &[u8]) -> bool {
        if chunk.is_empty() {
            return true;
        }
        if self.queued_bytes.saturating_add(chunk.len()) > self.max_bytes {
            self.dropped_chunks = self.dropped_chunks.saturating_add(1);
            #[cfg(feature = "logging")]
            apex::log::warn!(
                target: "apex.terminal",
                queued_bytes = self.queued_bytes,
                chunk_bytes = chunk.len(),
                max_bytes = self.max_bytes,
                "terminal pump backpressure dropped output chunk"
            );
            return false;
        }
        self.queued_bytes = self.queued_bytes.saturating_add(chunk.len());
        self.queue.push_back(chunk.to_vec());
        true
    }

    /// Feeds queued chunks into `model` until the queue drains or `budget` elapses.
    pub fn pump(&mut self, model: &mut TerminalModel, budget: Duration) -> PumpStats {
        let started = Instant::now();
        let mut chunks_processed = 0usize;
        let mut bytes_processed = 0usize;
        while let Some(chunk) = self.queue.pop_front() {
            self.queued_bytes = self.queued_bytes.saturating_sub(chunk.len());
            bytes_processed = bytes_processed.saturating_add(chunk.len());
            chunks_processed += 1;
            model.feed(&chunk);
            if started.elapsed() >= budget {
                break;
            }
        }
        PumpStats {
            chunks_processed,
            bytes_processed,
            remaining_chunks: self.queue.len(),
        }
    }

    /// Returns how many chunks were dropped due to queue saturation.
    #[must_use]
    pub const fn dropped_chunks(&self) -> u64 {
        self.dropped_chunks
    }

    /// Returns whether queued output awaits another pump tick.
    #[must_use]
    pub fn has_pending(&self) -> bool {
        !self.queue.is_empty()
    }
}

/// Safe piped child-process terminal session feeding stdout into a bounded [`TerminalPump`].
pub struct PipeSession {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<Vec<u8>>,
    pump: TerminalPump,
}

impl PipeSession {
    /// Spawns `program` with `args`, piping stdin and stdout without blocking the UI thread.
    ///
    /// # Errors
    /// Returns [`io::Error`] if the child process cannot be spawned.
    pub fn spawn(program: &str, args: &[&str], max_queue_bytes: usize) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(64);
        if let Some(mut reader) = stdout {
            let _ = thread::Builder::new()
                .name(String::from("apex-term-pipe"))
                .spawn(move || {
                    let mut buf = [0u8; 4096];
                    while let Ok(read) = reader.read(&mut buf) {
                        if read == 0 {
                            break;
                        }
                        if tx.send(buf[..read].to_vec()).is_err() {
                            break;
                        }
                    }
                });
        }
        Ok(Self {
            child,
            stdin,
            rx,
            pump: TerminalPump::new(max_queue_bytes),
        })
    }

    /// Writes encoded key/input bytes to the child process stdin.
    ///
    /// # Errors
    /// Returns [`io::Error`] if stdin is closed or writing fails.
    pub fn write_input(&mut self, bytes: &[u8]) -> io::Result<()> {
        let Some(stdin) = &mut self.stdin else {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "terminal stdin closed",
            ));
        };
        stdin.write_all(bytes)?;
        stdin.flush()
    }

    /// Pulls non-blocking stdout chunks and pumps them into `model` within `budget`.
    pub fn drain_into(&mut self, model: &mut TerminalModel, budget: Duration) -> PumpStats {
        while let Ok(chunk) = self.rx.try_recv() {
            let _ = self.pump.push_bytes(&chunk);
        }
        self.pump.pump(model, budget)
    }

    /// Polls whether the child process has exited.
    ///
    /// # Errors
    /// Returns [`io::Error`] if querying process status fails.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }
}

impl Drop for PipeSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
