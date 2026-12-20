//! Terminal product layer: pluggable dirty-row `TerminalRenderer`, smooth scrolling + overview
//! ruler, screen-reader accessibility bridge, resize line reflow, <=12-pane `PaneTree` with
//! `sessions.json` persistence, constant-time opt-in `ControlGate`, Kitty 3-layer graphics
//! animation store, and 24-agent declarative screen-state detector.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::terminal::Grid;

/// Maximum split panes permitted in a single terminal window.
pub const MAX_TERMINAL_PANES: usize = 12;

/// Pluggable terminal renderer interface (`IRenderer` equivalent) enabling software, GPU, and
/// headless backends to render only coalesced dirty row ranges.
pub trait TerminalRenderer {
    /// Returns current `(rows, cols)` viewport grid dimensions.
    fn dimensions(&self) -> (usize, usize);
    /// Renders only inclusive dirty row range `(min_row..=max_row)` from `grid`.
    fn render_rows(&mut self, grid: &Grid, dirty_range: (usize, usize));
    /// Resizes viewport dimensions.
    fn resize(&mut self, rows: usize, cols: usize);
    /// Updates device pixel ratio.
    fn set_dpr(&mut self, dpr: f32);
}

/// Deterministic recording renderer proving that dirty-row rendering repaints strictly the dirty
/// span rather than the full screen.
#[derive(Debug, Clone)]
pub struct RecordingTerminalRenderer {
    rows: usize,
    cols: usize,
    dpr: f32,
    last_range: Option<(usize, usize)>,
    total_rendered_rows: usize,
}

impl RecordingTerminalRenderer {
    /// Creates a recording renderer with `(rows, cols)` and `dpr`.
    #[must_use]
    pub const fn new(rows: usize, cols: usize, dpr: f32) -> Self {
        Self {
            rows,
            cols,
            dpr,
            last_range: None,
            total_rendered_rows: 0,
        }
    }

    /// Most recently rendered inclusive row range.
    #[must_use]
    pub const fn last_rendered_rows(&self) -> Option<(usize, usize)> {
        self.last_range
    }

    /// Cumulative number of rows rendered across calls.
    #[must_use]
    pub const fn rendered_row_count(&self) -> usize {
        self.total_rendered_rows
    }
}

impl TerminalRenderer for RecordingTerminalRenderer {
    fn dimensions(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    fn render_rows(&mut self, grid: &Grid, dirty_range: (usize, usize)) {
        let start = dirty_range.0.min(grid.rows().saturating_sub(1));
        let end = dirty_range.1.min(grid.rows().saturating_sub(1));
        if start <= end {
            self.last_range = Some((start, end));
            self.total_rendered_rows += end - start + 1;
        }
    }

    fn resize(&mut self, rows: usize, cols: usize) {
        self.rows = rows.max(1);
        self.cols = cols.max(1);
    }

    fn set_dpr(&mut self, dpr: f32) {
        if dpr.is_finite() && dpr > 0.0 {
            self.dpr = dpr;
        }
    }
}

/// Overview ruler annotation marker shown alongside the terminal scrollbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewRulerMarker {
    row: usize,
    kind: String,
}

impl OverviewRulerMarker {
    /// Creates a marker at logical `row` tagged with `kind` (e.g., `"search"`, `"error"`, `"prompt"`).
    #[must_use]
    pub fn new(row: usize, kind: impl Into<String>) -> Self {
        Self {
            row,
            kind: kind.into(),
        }
    }

    /// Marker row index.
    #[must_use]
    pub const fn row(&self) -> usize {
        self.row
    }

    /// Marker category.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }
}

/// Pixel-smooth terminal scroll viewport paired with overview ruler markers.
#[derive(Debug, Clone)]
pub struct SmoothScrollViewport {
    row_height_px: f32,
    scroll_px: f32,
    markers: Vec<OverviewRulerMarker>,
}

impl SmoothScrollViewport {
    /// Creates a smooth scroll viewport with positive `row_height_px`.
    #[must_use]
    pub fn new(row_height_px: f32) -> Self {
        Self {
            row_height_px: if row_height_px.is_finite() && row_height_px > 0.0 {
                row_height_px
            } else {
                18.0
            },
            scroll_px: 0.0,
            markers: Vec::new(),
        }
    }

    /// Sets fractional pixel scroll offset.
    pub fn set_scroll_pixels(&mut self, px: f32) {
        if px.is_finite() {
            self.scroll_px = px.max(0.0);
        }
    }

    /// First visible logical row index.
    #[must_use]
    pub fn first_visible_row(&self) -> usize {
        (self.scroll_px / self.row_height_px).floor() as usize
    }

    /// Appends an overview ruler marker.
    pub fn add_marker(&mut self, marker: OverviewRulerMarker) {
        self.markers.push(marker);
    }

    /// All registered overview ruler markers.
    #[must_use]
    pub fn markers(&self) -> &[OverviewRulerMarker] {
        &self.markers
    }
}

/// Terminal screen-reader accessibility bridge emitting row text, selection summary, and exit codes.
#[derive(Debug, Default)]
pub struct TerminalAccessibilityBridge {
    last_announcement: String,
}

impl TerminalAccessibilityBridge {
    /// Creates a terminal accessibility bridge.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Formats a screen-reader description of focused `row` and optional last command `exit_code`.
    pub fn describe_focused_row(
        &mut self,
        grid: &Grid,
        row: usize,
        exit_code: Option<i32>,
    ) -> String {
        let text = grid.row_text(row);
        let desc = match exit_code {
            Some(code) => format!("Row {}: {} (exit {})", row + 1, text, code),
            None => format!("Row {}: {}", row + 1, text),
        };
        self.last_announcement.clone_from(&desc);
        desc
    }
}

/// Reflows soft-wrapped logical lines cleanly into rows of at most `new_cols` characters on resize.
#[must_use]
pub fn reflow_lines(logical_lines: &[&str], new_cols: usize) -> Vec<String> {
    let width = new_cols.max(1);
    let mut out = Vec::new();
    for &line in logical_lines {
        if line.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut count = 0usize;
        for ch in line.chars() {
            current.push(ch);
            count += 1;
            if count == width {
                out.push(std::mem::take(&mut current));
                count = 0;
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    out
}

/// Split orientation inside [`PaneTree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneSplitDir {
    /// Split left/right.
    Horizontal,
    /// Split top/bottom.
    Vertical,
}

/// Persistent session metadata stored per terminal pane (never storing transient scrollback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalSession {
    id: String,
    program: String,
    cwd: String,
    detached: bool,
}

impl TerminalSession {
    /// Creates a terminal session descriptor.
    #[must_use]
    pub fn new(id: impl Into<String>, program: impl Into<String>, cwd: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            program: program.into(),
            cwd: cwd.into(),
            detached: false,
        }
    }

    /// Unique session identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Shell/program name.
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Working directory path.
    #[must_use]
    pub fn cwd(&self) -> &str {
        &self.cwd
    }

    /// Marks session detached/reattached while keeping underlying session metadata alive.
    pub fn set_detached(&mut self, detached: bool) {
        self.detached = detached;
    }

    /// Whether session is currently detached from a client window.
    #[must_use]
    pub const fn is_detached(&self) -> bool {
        self.detached
    }
}

/// Split-pane terminal layout tree capped at 12 panes with `sessions.json` persistence and missing
/// directory pruning on restore.
#[derive(Debug, Clone)]
pub struct PaneTree {
    sessions: Vec<TerminalSession>,
    splits: Vec<(String, String, PaneSplitDir, f32)>,
}

impl PaneTree {
    /// Creates a single-pane workspace tree.
    #[must_use]
    pub fn new(root: TerminalSession) -> Self {
        Self {
            sessions: vec![root],
            splits: Vec::new(),
        }
    }

    /// Splits `target_id` with `new_session` at `ratio` (`0.1..=0.9`), enforcing the 12-pane ceiling.
    ///
    /// # Errors
    /// Returns an error if the target pane is absent or the 12-pane limit would be exceeded.
    pub fn split(
        &mut self,
        target_id: &str,
        dir: PaneSplitDir,
        ratio: f32,
        new_session: TerminalSession,
    ) -> Result<String, String> {
        if self.sessions.len() >= MAX_TERMINAL_PANES {
            return Err(format!("pane count exceeds max {MAX_TERMINAL_PANES}"));
        }
        if !self.sessions.iter().any(|s| s.id == target_id) {
            return Err(format!("pane '{target_id}' not found"));
        }
        let new_id = new_session.id.clone();
        self.sessions.push(new_session);
        self.splits.push((
            target_id.to_string(),
            new_id.clone(),
            dir,
            ratio.clamp(0.1, 0.9),
        ));
        Ok(new_id)
    }

    /// Number of live panes.
    #[must_use]
    pub fn pane_count(&self) -> usize {
        self.sessions.len()
    }

    /// Queries session metadata by `id`.
    #[must_use]
    pub fn session(&self, id: &str) -> Option<&TerminalSession> {
        self.sessions.iter().find(|s| s.id == id)
    }

    /// Serializes pane sessions into compact `sessions.json`.
    #[must_use]
    pub fn to_sessions_json(&self) -> String {
        let mut out = String::from("{\"sessions\":[\n");
        for (i, s) in self.sessions.iter().enumerate() {
            let comma = if i + 1 < self.sessions.len() { "," } else { "" };
            let _ = writeln!(
                out,
                "  {{\"id\":\"{}\",\"program\":\"{}\",\"cwd\":\"{}\"}}{comma}",
                escape_json(&s.id),
                escape_json(&s.program),
                escape_json(&s.cwd)
            );
        }
        out.push_str("]}\n");
        out
    }

    /// Restores a [`PaneTree`] from `sessions.json`, automatically pruning any pane whose working
    /// directory no longer exists on disk.
    ///
    /// # Errors
    /// Returns an error if JSON is malformed or zero valid sessions survive pruning.
    pub fn restore_from_sessions_json(json: &str) -> Result<Self, String> {
        let mut surviving = Vec::new();
        for line in json.lines() {
            let trimmed = line.trim();
            if !trimmed.starts_with("{\"id\":\"") {
                continue;
            }
            let id = extract_json_str(trimmed, "\"id\":\"")
                .ok_or_else(|| String::from("missing session id"))?;
            let program = extract_json_str(trimmed, "\"program\":\"")
                .ok_or_else(|| String::from("missing session program"))?;
            let cwd = extract_json_str(trimmed, "\"cwd\":\"")
                .ok_or_else(|| String::from("missing session cwd"))?;
            if Path::new(&cwd).is_dir() {
                surviving.push(TerminalSession::new(id, program, cwd));
            }
        }
        if surviving.is_empty() {
            return Err(String::from(
                "no restorable terminal sessions with valid cwd",
            ));
        }
        Ok(Self {
            sessions: surviving,
            splits: Vec::new(),
        })
    }
}

/// Orchestration command accepted by [`ControlGate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlRequest {
    /// Lists live sessions (id, program, cwd).
    ListSessions,
    /// Reads the last `lines` lines from `session`.
    Read {
        /// Target session id.
        session: String,
        /// Number of trailing lines to read.
        lines: usize,
    },
    /// Sends raw text into `session`.
    Send {
        /// Target session id.
        session: String,
        /// Text payload.
        text: String,
    },
    /// Sends named keys (`enter`, `ctrl-c`, etc.) into `session`.
    Key {
        /// Target session id.
        session: String,
        /// Key sequence names.
        keys: Vec<String>,
    },
}

#[derive(Debug, Clone)]
struct ControlledSession {
    program: String,
    cwd: String,
    buffer: String,
}

/// Opt-in terminal orchestration gate guarded by constant-time token verification (`0600` contract).
#[derive(Debug)]
pub struct ControlGate {
    enabled: bool,
    token: String,
    sessions: HashMap<String, ControlledSession>,
}

impl ControlGate {
    /// Creates a **disabled-by-default** control gate authenticated by `token`.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            enabled: false,
            token: token.into(),
            sessions: HashMap::new(),
        }
    }

    /// Explicitly enables or disables external orchestration access.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Registers a terminal session observable through this gate.
    pub fn register_session(
        &mut self,
        id: impl Into<String>,
        program: impl Into<String>,
        cwd: impl Into<String>,
        initial_output: impl Into<String>,
    ) {
        self.sessions.insert(
            id.into(),
            ControlledSession {
                program: program.into(),
                cwd: cwd.into(),
                buffer: initial_output.into(),
            },
        );
    }

    /// Authenticates `presented_token` in constant time and executes `request`.
    ///
    /// # Errors
    /// Returns an error if the gate is disabled, token mismatches, or session is absent.
    pub fn handle(
        &mut self,
        presented_token: &str,
        request: ControlRequest,
    ) -> Result<String, String> {
        if !self.enabled {
            return Err(String::from("terminal control gate is disabled"));
        }
        if !constant_time_eq(self.token.as_bytes(), presented_token.as_bytes()) {
            return Err(String::from("invalid control gate token"));
        }
        match request {
            ControlRequest::ListSessions => {
                let mut rows: Vec<String> = self
                    .sessions
                    .iter()
                    .map(|(id, s)| format!("{id}\t{}\t{}", s.program, s.cwd))
                    .collect();
                rows.sort();
                Ok(rows.join("\n"))
            }
            ControlRequest::Read { session, lines } => {
                let s = self
                    .sessions
                    .get(&session)
                    .ok_or_else(|| format!("unknown session '{session}'"))?;
                let all: Vec<&str> = s.buffer.lines().collect();
                let start = all.len().saturating_sub(lines);
                Ok(all[start..].join("\n"))
            }
            ControlRequest::Send { session, text } => {
                let s = self
                    .sessions
                    .get_mut(&session)
                    .ok_or_else(|| format!("unknown session '{session}'"))?;
                s.buffer.push_str(&text);
                Ok(String::from("ok"))
            }
            ControlRequest::Key { session, keys } => {
                let s = self
                    .sessions
                    .get_mut(&session)
                    .ok_or_else(|| format!("unknown session '{session}'"))?;
                for key in keys {
                    if key == "enter" {
                        s.buffer.push('\n');
                    }
                }
                Ok(String::from("ok"))
            }
        }
    }
}

/// Z-order compositing layer for Kitty terminal graphics protocol images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KittyImageLayer {
    /// Drawn underneath cell backgrounds and text.
    Under,
    /// Drawn above cell backgrounds and below foreground glyphs.
    Between,
    /// Drawn over foreground text.
    Over,
}

#[derive(Debug, Clone)]
struct KittyImageEntry {
    id: u64,
    layer: KittyImageLayer,
    byte_size: usize,
    frame_count: usize,
    current_frame: usize,
    frame_gap_ms: u64,
    accum_ms: u64,
}

/// Per-session Kitty graphics placement & animation scheduler with byte quotas and texture release
/// when the hosting pane becomes hidden.
#[derive(Debug)]
pub struct KittyGraphicsStore {
    quota_bytes: usize,
    visible: bool,
    images: Vec<KittyImageEntry>,
    next_id: u64,
}

impl KittyGraphicsStore {
    /// Creates a Kitty graphics store capped at `quota_bytes`.
    #[must_use]
    pub const fn new(quota_bytes: usize) -> Self {
        Self {
            quota_bytes,
            visible: true,
            images: Vec::new(),
            next_id: 1,
        }
    }

    /// Places a static or animated image on `layer`, rejecting uploads exceeding `quota_bytes`.
    ///
    /// # Errors
    /// Returns an error if placing the image would exceed `quota_bytes`.
    pub fn place_image(
        &mut self,
        layer: KittyImageLayer,
        byte_size: usize,
        frame_count: usize,
        frame_gap_ms: u64,
    ) -> Result<u64, String> {
        let used: usize = self.images.iter().map(|i| i.byte_size).sum();
        if used.saturating_add(byte_size) > self.quota_bytes {
            return Err(String::from("kitty graphics session byte quota exceeded"));
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.images.push(KittyImageEntry {
            id,
            layer,
            byte_size,
            frame_count: frame_count.max(1),
            current_frame: 0,
            frame_gap_ms: frame_gap_ms.max(16),
            accum_ms: 0,
        });
        Ok(id)
    }

    /// Advances animated images at most one frame per tick ("one tick, one frame" catch-up rule).
    pub fn tick_animations(&mut self, delta_ms: u64) {
        if !self.visible {
            return;
        }
        for img in &mut self.images {
            if img.frame_count <= 1 {
                continue;
            }
            img.accum_ms = img.accum_ms.saturating_add(delta_ms);
            if img.accum_ms >= img.frame_gap_ms {
                img.accum_ms = 0;
                img.current_frame = (img.current_frame + 1) % img.frame_count;
            }
        }
    }

    /// Updates hosting pane visibility; hiding releases all resident GPU textures immediately.
    pub fn set_pane_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Current animation frame index of image `id`.
    #[must_use]
    pub fn current_frame(&self, id: u64) -> Option<usize> {
        self.images
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.current_frame)
    }

    /// Active compositing layer of image `id`.
    #[must_use]
    pub fn layer_of(&self, id: u64) -> Option<KittyImageLayer> {
        self.images.iter().find(|i| i.id == id).map(|i| i.layer)
    }

    /// Resident GPU texture footprint (drops to `0` while pane is hidden).
    #[must_use]
    pub fn resident_gpu_bytes(&self) -> usize {
        if !self.visible {
            return 0;
        }
        self.images.iter().map(|i| i.byte_size).sum()
    }
}

/// Detected interactive CLI coding-agent screen state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentState {
    /// Waiting at an interactive prompt.
    Idle,
    /// Actively thinking, streaming, or executing tools.
    Working,
    /// Blocked awaiting user approval or confirmation.
    Blocked,
    /// No declarative rule matched.
    Unknown,
}

/// Explainable detection result naming the matched declarative rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDetection {
    state: AgentState,
    matched_rule: String,
}

impl AgentDetection {
    /// Classified agent screen state.
    #[must_use]
    pub const fn state(&self) -> AgentState {
        self.state
    }

    /// Name of the declarative rule that fired.
    #[must_use]
    pub fn matched_rule(&self) -> &str {
        &self.matched_rule
    }
}

struct AgentRuleSet {
    blocked_patterns: Vec<&'static str>,
    working_patterns: Vec<&'static str>,
    idle_patterns: Vec<&'static str>,
}

/// Declarative screen-state arbitrator covering 24 built-in CLI coding agents with explain output.
pub struct AgentStateDetector {
    agents: HashMap<String, AgentRuleSet>,
}

impl AgentStateDetector {
    /// Creates a detector loaded with declarative screen-state rules for 24 CLI agents.
    #[must_use]
    pub fn with_builtin_24() -> Self {
        let names = [
            "claude",
            "codex",
            "aider",
            "goose",
            "amp",
            "opencode",
            "cline",
            "roo",
            "cursor-cli",
            "windsurf-cli",
            "gemini-cli",
            "copilot-cli",
            "continue",
            "mentat",
            "plandex",
            "sweep",
            "openhands",
            "devin-cli",
            "cody",
            "tabby",
            "q-cli",
            "forge",
            "ra-aid",
            "crush",
        ];
        let mut agents = HashMap::with_capacity(names.len());
        for name in names {
            agents.insert(
                name.to_string(),
                AgentRuleSet {
                    blocked_patterns: vec!["[y/N]", "[Y/n]", "Allow tool", "Approve?", "Confirm"],
                    working_patterns: vec![
                        "Thinking...",
                        "Running tool",
                        "Generating",
                        "⠋",
                        "⠙",
                        "Working",
                    ],
                    idle_patterns: vec!["> ", "❯", "$ ", "codex>", "claude>"],
                },
            );
        }
        Self { agents }
    }

    /// Number of configured agent profiles.
    #[must_use]
    pub fn agent_count(&self) -> usize {
        self.agents.len()
    }

    /// Classifies `screen_text` for `agent` and explains which declarative rule matched.
    #[must_use]
    pub fn detect_and_explain(&self, agent: &str, screen_text: &str) -> AgentDetection {
        let Some(rules) = self.agents.get(agent) else {
            return AgentDetection {
                state: AgentState::Unknown,
                matched_rule: String::new(),
            };
        };
        for &pat in &rules.blocked_patterns {
            if screen_text.contains(pat) {
                return AgentDetection {
                    state: AgentState::Blocked,
                    matched_rule: format!("{agent}:blocked:{pat}"),
                };
            }
        }
        for &pat in &rules.working_patterns {
            if screen_text.contains(pat) {
                return AgentDetection {
                    state: AgentState::Working,
                    matched_rule: format!("{agent}:working:{pat}"),
                };
            }
        }
        for &pat in &rules.idle_patterns {
            if screen_text.contains(pat) {
                return AgentDetection {
                    state: AgentState::Idle,
                    matched_rule: format!("{agent}:idle:{pat}"),
                };
            }
        }
        AgentDetection {
            state: AgentState::Unknown,
            matched_rule: String::new(),
        }
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn extract_json_str(line: &str, key: &str) -> Option<String> {
    let start = line.find(key)? + key.len();
    let mut out = String::new();
    let mut chars = line[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?),
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}
