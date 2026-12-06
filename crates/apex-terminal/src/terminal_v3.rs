//! V3 Terminal 2.0 extensions: `PtyTransport` trait + SIGWINCH resize contract, programming
//! ligature detection, Sixel header decoding, `minimumContrastRatio` foreground lifting,
//! multi-pane `BroadcastInputGroup`, 20-line live-region cap, search UI, and SSH reconnect model.

use std::collections::{BTreeMap, VecDeque};

/// Terminal character-cell dimensions (`rows x cols`) carried across PTY `SIGWINCH` resizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtySize {
    rows: u16,
    cols: u16,
}

impl PtySize {
    /// Creates a non-zero PTY grid size.
    #[must_use]
    pub fn new(rows: u16, cols: u16) -> Self {
        Self {
            rows: rows.max(1),
            cols: cols.max(1),
        }
    }

    /// Row count.
    #[must_use]
    pub const fn rows(self) -> u16 {
        self.rows
    }

    /// Column count.
    #[must_use]
    pub const fn cols(self) -> u16 {
        self.cols
    }
}

/// Platform-agnostic PTY transport abstraction (`ConPTY` / Unix `openpty` / headless mock).
pub trait PtyTransport {
    /// Writes input bytes to the PTY slave.
    ///
    /// # Errors
    /// Returns an error string on I/O failure.
    fn write_all(&mut self, bytes: &[u8]) -> Result<(), String>;
    /// Updates PTY dimensions and signals `SIGWINCH` to the child foreground process group.
    ///
    /// # Errors
    /// Returns an error string if resizing fails.
    fn resize(&mut self, size: PtySize) -> Result<(), String>;
    /// Current PTY size.
    fn size(&self) -> PtySize;
}

/// Deterministic in-memory PTY session verifying write/resize/`SIGWINCH` contracts without unsafe FFI.
#[derive(Debug, Clone)]
pub struct MockPtySession {
    shell: String,
    size: PtySize,
    sigwinch_count: usize,
    written: Vec<u8>,
}

impl MockPtySession {
    /// Spawns a mock PTY session for `shell` at `size`.
    #[must_use]
    pub fn spawn(shell: impl Into<String>, size: PtySize) -> Self {
        Self {
            shell: shell.into(),
            size,
            sigwinch_count: 0,
            written: Vec::new(),
        }
    }

    /// Configured shell executable name.
    #[must_use]
    pub fn shell(&self) -> &str {
        &self.shell
    }

    /// Number of `SIGWINCH` resize signals delivered.
    #[must_use]
    pub const fn sigwinch_count(&self) -> usize {
        self.sigwinch_count
    }

    /// Drains bytes written to the PTY slave.
    pub fn drain_written(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.written)
    }
}

impl PtyTransport for MockPtySession {
    fn write_all(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.written.extend_from_slice(bytes);
        Ok(())
    }

    fn resize(&mut self, size: PtySize) -> Result<(), String> {
        if self.size != size {
            self.size = size;
            self.sigwinch_count += 1;
        }
        Ok(())
    }

    fn size(&self) -> PtySize {
        self.size
    }
}

/// Detected programming-font ligature run `(col_start, token)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigatureRun {
    col_start: usize,
    token: &'static str,
}

impl LigatureRun {
    /// Starting column offset of the ligature.
    #[must_use]
    pub const fn col_start(&self) -> usize {
        self.col_start
    }

    /// Matched multi-character operator token.
    #[must_use]
    pub const fn token(&self) -> &'static str {
        self.token
    }
}

/// Scans a monospace row for multi-character programming ligature runs (`===`, `!==`, `->`, `=>`, `!=`, `<=`, `>=`, `::`).
#[derive(Debug, Default)]
pub struct LigatureDetector;

impl LigatureDetector {
    /// Returns all non-overlapping ligature runs in `row`.
    #[must_use]
    pub fn detect_runs(row: &str) -> Vec<LigatureRun> {
        const PATTERNS: &[&str] = &["===", "!==", "->", "=>", "!=", "<=", ">=", "::"];
        let mut runs = Vec::new();
        let mut i = 0usize;
        while i < row.len() {
            let mut matched = false;
            for &pat in PATTERNS {
                if row[i..].starts_with(pat) {
                    runs.push(LigatureRun {
                        col_start: i,
                        token: pat,
                    });
                    i += pat.len();
                    matched = true;
                    break;
                }
            }
            if !matched {
                i += row[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
        runs
    }
}

/// Parsed Sixel graphics header metadata (`DCS Pq "Pan;Pad;Ph;Pv ... ST`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SixelImageHeader {
    width: u32,
    height: u32,
}

impl SixelImageHeader {
    /// Pixel width decoded from the raster attributes parameter.
    #[must_use]
    pub const fn width(self) -> u32 {
        self.width
    }

    /// Pixel height decoded from the raster attributes parameter.
    #[must_use]
    pub const fn height(self) -> u32 {
        self.height
    }
}

/// Decodes Sixel DCS raster dimensions (`"Pan;Pad;Width;Height`) from an escape payload.
#[must_use]
pub fn decode_sixel_header(sequence: &str) -> Option<SixelImageHeader> {
    let start = sequence.find("\x1bPq")?;
    let body = &sequence[start + 3..];
    let quote = body.find('"')?;
    let params = &body[quote + 1..];
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in params.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if ch == ';' {
            nums.push(cur.parse::<u32>().ok()?);
            cur.clear();
        } else {
            if !cur.is_empty() {
                nums.push(cur.parse::<u32>().ok()?);
            }
            break;
        }
    }
    if nums.len() >= 4 && nums[2] > 0 && nums[3] > 0 {
        Some(SixelImageHeader {
            width: nums[2],
            height: nums[3],
        })
    } else {
        None
    }
}

/// Adjusts packed `0xRRGGBBAA` foreground color luminance until WCAG contrast against `bg_rgba`
/// reaches `min_ratio` (xterm.js `minimumContrastRatio` equivalent).
#[must_use]
pub fn ensure_minimum_contrast(fg_rgba: u32, bg_rgba: u32, min_ratio: f64) -> u32 {
    let target = min_ratio.clamp(1.0, 21.0);
    if contrast_u32(fg_rgba, bg_rgba) >= target {
        return fg_rgba;
    }
    let bg_l = luminance_u32(bg_rgba);
    let lighten = bg_l < 0.179;
    let [mut r, mut g, mut b, a] = fg_rgba.to_be_bytes();
    for step in 1..=16 {
        let t = step as f32 / 16.0;
        let nr = if lighten {
            (f32::from(r) + (255.0 - f32::from(r)) * t).round() as u8
        } else {
            (f32::from(r) * (1.0 - t)).round() as u8
        };
        let ng = if lighten {
            (f32::from(g) + (255.0 - f32::from(g)) * t).round() as u8
        } else {
            (f32::from(g) * (1.0 - t)).round() as u8
        };
        let nb = if lighten {
            (f32::from(b) + (255.0 - f32::from(b)) * t).round() as u8
        } else {
            (f32::from(b) * (1.0 - t)).round() as u8
        };
        let cand = u32::from_be_bytes([nr, ng, nb, a]);
        if contrast_u32(cand, bg_rgba) >= target {
            return cand;
        }
        r = nr;
        g = ng;
        b = nb;
    }
    if lighten {
        u32::from_be_bytes([255, 255, 255, a])
    } else {
        u32::from_be_bytes([0, 0, 0, a])
    }
}

fn luminance_u32(rgba: u32) -> f64 {
    let [r, g, b, _] = rgba.to_be_bytes();
    let lin = |c: u8| {
        let v = f64::from(c) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

fn contrast_u32(a: u32, b: u32) -> f64 {
    let l1 = luminance_u32(a);
    let l2 = luminance_u32(b);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Multi-pane broadcast input fan-out group.
#[derive(Debug, Default)]
pub struct BroadcastInputGroup {
    queues: BTreeMap<String, Vec<u8>>,
}

impl BroadcastInputGroup {
    /// Creates an empty broadcast input group.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Joins `pane_id` into the broadcast group.
    pub fn add_pane(&mut self, pane_id: impl Into<String>) {
        self.queues.entry(pane_id.into()).or_default();
    }

    /// Fans out `bytes` identically to every subscribed pane.
    pub fn broadcast(&mut self, bytes: &[u8]) {
        for buf in self.queues.values_mut() {
            buf.extend_from_slice(bytes);
        }
    }

    /// Drains queued broadcast bytes for `pane_id`.
    pub fn drain_pane(&mut self, pane_id: &str) -> Vec<u8> {
        self.queues
            .get_mut(pane_id)
            .map(std::mem::take)
            .unwrap_or_default()
    }
}

/// Screen-reader live announcement throttle capping output at `max_lines` (default 20) per flush.
#[derive(Debug)]
pub struct TerminalLiveFeed {
    max_lines: usize,
    queue: VecDeque<String>,
}

impl TerminalLiveFeed {
    /// Creates a throttled live feed keeping only the newest `max_lines` lines per flush.
    #[must_use]
    pub fn new(max_lines: usize) -> Self {
        Self {
            max_lines: max_lines.max(1),
            queue: VecDeque::new(),
        }
    }

    /// Appends a new terminal output line, evicting oldest lines past `max_lines`.
    pub fn push_line(&mut self, line: String) {
        if self.queue.len() >= self.max_lines {
            self.queue.pop_front();
        }
        self.queue.push_back(line);
    }

    /// Drains the bounded announcement batch.
    pub fn take_batch(&mut self) -> Vec<String> {
        self.queue.drain(..).collect()
    }
}

/// Terminal search UI navigation cursor over matched `(row, col)` coordinates.
#[derive(Debug, Default)]
pub struct TerminalSearchUi {
    matches: Vec<(usize, usize)>,
    index: usize,
}

impl TerminalSearchUi {
    /// Creates an empty terminal search UI state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the active match list and resets cursor to 0.
    pub fn set_matches(&mut self, matches: Vec<(usize, usize)>) {
        self.matches = matches;
        self.index = 0;
    }

    /// Advances to the next search match with wrap-around.
    pub fn next(&mut self) {
        if !self.matches.is_empty() {
            self.index = (self.index + 1) % self.matches.len();
        }
    }

    /// Active match `(row, col)`.
    #[must_use]
    pub fn current(&self) -> Option<(usize, usize)> {
        self.matches.get(self.index).copied()
    }
}

/// Connection lifecycle of an [`SshSessionModel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshState {
    /// Not connected.
    Disconnected,
    /// Active authenticated session.
    Connected,
    /// Dropped and attempting automatic reconnect.
    Reconnecting,
}

/// Terminal SSH/port-forward profile and reconnect state machine.
#[derive(Debug, Clone)]
pub struct SshSessionModel {
    host: String,
    port: u16,
    user: String,
    forwards: Vec<(u16, u16)>,
    state: SshState,
}

impl SshSessionModel {
    /// Creates a disconnected SSH profile.
    #[must_use]
    pub fn new(host: impl Into<String>, port: u16, user: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port,
            user: user.into(),
            forwards: Vec::new(),
            state: SshState::Disconnected,
        }
    }

    /// Registers a local-to-remote TCP port forward rule.
    pub fn add_port_forward(&mut self, local_port: u16, remote_port: u16) {
        self.forwards.push((local_port, remote_port));
    }

    /// Transitions session to [`SshState::Connected`].
    pub fn connect(&mut self) {
        self.state = SshState::Connected;
    }

    /// Transitions session to [`SshState::Reconnecting`] on transport drop.
    pub fn on_disconnect(&mut self) {
        self.state = SshState::Reconnecting;
    }

    /// Current connection state.
    #[must_use]
    pub const fn state(&self) -> SshState {
        self.state
    }

    /// Target `user@host:port` display endpoint.
    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("{}@{}:{}", self.user, self.host, self.port)
    }
}
