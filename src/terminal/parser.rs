//! State-machine VT/ANSI parser driving primary/alternate [`Grid`] buffers.

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::terminal::cell::{Cell, CellFlags, ExtendedCell};
use crate::terminal::grid::{Grid, LineShift, TerminalImeOverlay};

/// Semantic shell integration marker parsed from OSC 133 (`A` / `B` / `C` / `D`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellPromptMarker {
    /// OSC 133;A — prompt started on row.
    PromptStart(usize),
    /// OSC 133;B — user input started on row.
    CommandInputStart(usize),
    /// OSC 133;C — command execution started on row.
    CommandExecuted(usize),
    /// OSC 133;D;exit_code — command finished on row with exit status.
    CommandFinished(usize, i32),
}

type OscCallback = Arc<dyn Fn(&str) + Send + Sync>;

const DEFAULT_FG: u32 = 0xE6ED_F3FF;
const DEFAULT_BG: u32 = 0x0D11_17FF;

const ANSI_PALETTE: [u32; 16] = [
    0x161B_22FF, // black
    0xF851_49FF, // red
    0x3FB9_50FF, // green
    0xD299_22FF, // yellow
    0x58A6_FFFF, // blue
    0xBC8C_FFFF, // magenta
    0x39C5_CFFF, // cyan
    0xE6ED_F3FF, // white
    0x6E76_81FF,
    0xFF7B_72FF,
    0x56D3_64FF,
    0xE3B3_41FF,
    0x79C0_FFFF,
    0xD2A8_FFFF,
    0x56D4_DDFF,
    0xFFFF_FFFF,
];

fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    u32::from_be_bytes([red, green, blue, 255])
}

fn indexed_color(index: u8) -> u32 {
    match index {
        0..=15 => ANSI_PALETTE[usize::from(index)],
        16..=231 => {
            let cube = [0, 95, 135, 175, 215, 255];
            let index = usize::from(index - 16);
            rgb(cube[index / 36], cube[index / 6 % 6], cube[index % 6])
        }
        232..=255 => {
            let shade = 8 + (index - 232) * 10;
            rgb(shade, shade, shade)
        }
    }
}

fn extended_color<'a>(mode: &str, fields: &mut impl Iterator<Item = &'a str>) -> Option<u32> {
    match mode {
        "5" => Some(indexed_color(fields.next()?.parse().ok()?)),
        "2" => {
            // Consume all three operands even when a component is invalid.
            let (red, green, blue) = (fields.next()?, fields.next()?, fields.next()?);
            Some(rgb(
                red.parse().ok()?,
                green.parse().ok()?,
                blue.parse().ok()?,
            ))
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParseState {
    Ground,
    Escape,
    Csi { params: String, private: bool },
    DiscardCsi,
    Osc { buf: String },
}

/// Complete headless terminal model holding primary/alt screen grids, cursor, SGR state,
/// DEC 2026 sync-update state, semantic OSC shell integration, dynamic handlers, and IME overlay.
#[derive(Clone)]
pub struct TerminalModel {
    primary: Grid,
    alt: Grid,
    in_alt: bool,
    cursor_row: usize,
    cursor_col: usize,
    last_written_cell: Option<(usize, usize)>,
    wrap_pending: bool,
    saved_cursor: (usize, usize, bool),
    margins: [Range<usize>; 2],
    fg: u32,
    bg: u32,
    flags: CellFlags,
    title: String,
    cwd: Option<String>,
    program_status: Option<String>,
    last_exit_code: Option<i32>,
    shell_markers: Vec<ShellPromptMarker>,
    notifications: Vec<String>,
    sync_update: bool,
    active_hyperlink: Option<String>,
    clipboard_writes: Vec<String>,
    osc_handlers: HashMap<String, OscCallback>,
    state: ParseState,
    utf8_tail: Vec<u8>,
    ime: Option<TerminalImeOverlay>,
}

impl fmt::Debug for TerminalModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TerminalModel")
            .field("in_alt", &self.in_alt)
            .field("cursor", &(self.cursor_row, self.cursor_col))
            .field("sync_update", &self.sync_update)
            .field("title", &self.title)
            .field("cwd", &self.cwd)
            .finish()
    }
}

impl TerminalModel {
    /// Creates a `rows x cols` terminal with bounded `scrollback_limit` on the primary buffer
    /// (alternate screen has zero scrollback).
    #[must_use]
    pub fn new(rows: usize, cols: usize, scrollback_limit: usize) -> Self {
        Self {
            primary: Grid::new(rows, cols, scrollback_limit),
            alt: Grid::new(rows, cols, 0),
            in_alt: false,
            cursor_row: 0,
            cursor_col: 0,
            last_written_cell: None,
            wrap_pending: false,
            saved_cursor: (0, 0, false),
            margins: std::array::from_fn(|_| 0..rows.max(1)),
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
            flags: CellFlags::NONE,
            title: String::new(),
            cwd: None,
            program_status: None,
            last_exit_code: None,
            shell_markers: Vec::new(),
            notifications: Vec::new(),
            sync_update: false,
            active_hyperlink: None,
            clipboard_writes: Vec::new(),
            osc_handlers: HashMap::new(),
            state: ParseState::Ground,
            utf8_tail: Vec::new(),
            ime: None,
        }
    }

    /// Registers a runtime custom OSC handler invoked whenever `OSC <code>;<payload> BEL` arrives.
    pub fn register_osc_handler(
        &mut self,
        code: impl Into<String>,
        handler: impl Fn(&str) + Send + Sync + 'static,
    ) {
        self.osc_handlers.insert(code.into(), Arc::new(handler));
    }

    /// Returns whether DEC 2026 synchronized update mode (`?2026h`) is currently buffering output.
    #[must_use]
    pub const fn is_sync_update_active(&self) -> bool {
        self.sync_update
    }

    /// Consumes coalesced dirty rows only when DEC 2026 synchronized batching is inactive.
    pub fn take_presentable_dirty_rows(&mut self) -> Option<(usize, usize)> {
        if self.sync_update {
            return None;
        }
        self.active_grid_mut().take_dirty_rows()
    }

    /// Most recent working directory reported via OSC 7.
    #[must_use]
    pub fn cwd(&self) -> Option<&str> {
        self.cwd.as_deref()
    }

    /// Most recent program status reported via OSC 7501.
    #[must_use]
    pub fn program_status(&self) -> Option<&str> {
        self.program_status.as_deref()
    }

    /// Most recent command exit status reported via OSC 133;D.
    #[must_use]
    pub const fn last_exit_code(&self) -> Option<i32> {
        self.last_exit_code
    }

    /// Recorded OSC 133 semantic shell markers.
    #[must_use]
    pub fn shell_markers(&self) -> &[ShellPromptMarker] {
        &self.shell_markers
    }

    /// Drains notifications reported via OSC 9 / 99 / 777.
    pub fn take_notifications(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notifications)
    }

    fn sync_ime_cursor(&mut self) {
        if let Some(overlay) = &mut self.ime {
            overlay.set_cursor(self.cursor_row, self.cursor_col);
        }
    }

    /// Feeds raw VT/UTF-8 bytes from a PTY or test stream into the parser state machine.
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut tail = std::mem::take(&mut self.utf8_tail);
        let mut remaining = if tail.is_empty() {
            bytes
        } else {
            tail.extend_from_slice(bytes);
            &tail[..]
        };
        loop {
            match std::str::from_utf8(remaining) {
                Ok(text) => {
                    for ch in text.chars() {
                        self.step(ch);
                    }
                    break;
                }
                Err(error) => {
                    let (valid, invalid) = remaining.split_at(error.valid_up_to());
                    for ch in std::str::from_utf8(valid).unwrap_or_default().chars() {
                        self.step(ch);
                    }
                    let Some(len) = error.error_len() else {
                        // A PTY read can split a codepoint; carry at most three bytes forward.
                        self.utf8_tail.extend_from_slice(invalid);
                        break;
                    };
                    self.step(char::REPLACEMENT_CHARACTER);
                    remaining = &invalid[len..];
                }
            }
        }
        self.sync_ime_cursor();
        #[cfg(feature = "logging")]
        apex::log::trace!(
            target: "apex.terminal",
            bytes = bytes.len(),
            row = self.cursor_row,
            col = self.cursor_col,
            "terminal stream chunk applied"
        );
    }

    /// Returns a reference to the currently visible screen grid (primary or alt).
    #[must_use]
    pub const fn active_grid(&self) -> &Grid {
        if self.in_alt {
            &self.alt
        } else {
            &self.primary
        }
    }

    /// Returns a mutable reference to the active grid.
    pub const fn active_grid_mut(&mut self) -> &mut Grid {
        if self.in_alt {
            &mut self.alt
        } else {
            &mut self.primary
        }
    }

    /// Returns true when the alternate screen buffer (`CSI ?1049h`) is active.
    #[must_use]
    pub const fn is_alt_screen(&self) -> bool {
        self.in_alt
    }

    /// Current zero-based `(row, col)` cursor position.
    #[must_use]
    pub const fn cursor(&self) -> (usize, usize) {
        (self.cursor_row, self.cursor_col)
    }

    /// Most recent OSC window title (`ESC ] 0 ; title BEL`).
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Drains decoded clipboard text payloads emitted via OSC 52 (`ESC ] 52 ; sel ; base64 BEL`).
    pub fn take_clipboard_writes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.clipboard_writes)
    }

    /// Anchors a decoded inline image asset to the current cursor line and column.
    pub fn attach_image_at_cursor(
        &mut self,
        asset_id: u64,
        width_cells: usize,
        height_cells: usize,
    ) -> u64 {
        let row = self.cursor_row;
        let col = self.cursor_col;
        self.active_grid_mut()
            .attach_image(row, col, asset_id, width_cells, height_cells)
            .unwrap_or(0)
    }

    /// Updates the uncommitted IME composition overlay at the current cursor location.
    pub fn set_ime_preedit(&mut self, preedit: Option<String>) {
        self.ime = preedit.and_then(|text| {
            if text.is_empty() {
                None
            } else {
                Some(TerminalImeOverlay::new(
                    self.cursor_row,
                    self.cursor_col,
                    text,
                ))
            }
        });
    }

    /// Returns the active IME overlay, if any.
    #[must_use]
    pub const fn ime_overlay(&self) -> Option<&TerminalImeOverlay> {
        self.ime.as_ref()
    }

    fn step(&mut self, ch: char) {
        let current = std::mem::replace(&mut self.state, ParseState::Ground);
        match current {
            ParseState::Ground => self.handle_ground(ch),
            ParseState::Escape => match ch {
                '[' => {
                    self.state = ParseState::Csi {
                        params: String::new(),
                        private: false,
                    };
                }
                ']' => {
                    self.state = ParseState::Osc { buf: String::new() };
                }
                'D' => self.newline(),
                'E' => {
                    self.cursor_col = 0;
                    self.newline();
                }
                'M' => self.reverse_index(),
                _ => self.state = ParseState::Ground,
            },
            ParseState::Csi {
                mut params,
                mut private,
            } => {
                if params.is_empty() && ch == '?' {
                    private = true;
                    self.state = ParseState::Csi { params, private };
                } else if ch.is_ascii_digit() || matches!(ch, ';' | ':') {
                    if params.len() < 256 {
                        params.push(ch);
                        self.state = ParseState::Csi { params, private };
                    } else {
                        self.state = ParseState::DiscardCsi;
                    }
                } else if ch == '\x1b' {
                    self.state = ParseState::Escape;
                } else {
                    self.execute_csi(ch, &params, private);
                }
            }
            ParseState::DiscardCsi => match ch {
                '\x1b' => self.state = ParseState::Escape,
                '\x18' | '\x1a' | '@'..='~' => {}
                _ => self.state = ParseState::DiscardCsi,
            },
            ParseState::Osc { mut buf } => {
                if ch == '\x07' {
                    self.execute_osc(&buf);
                    self.state = ParseState::Ground;
                } else if buf.len() < 4096 {
                    buf.push(ch);
                    self.state = ParseState::Osc { buf };
                }
            }
        }
    }

    fn handle_ground(&mut self, ch: char) {
        match ch {
            '\x1b' => self.state = ParseState::Escape,
            '\r' => {
                self.cursor_col = 0;
                self.clear_pending_text();
            }
            '\n' => self.newline(),
            '\x08' => {
                self.cursor_col = self.cursor_col.saturating_sub(1);
                self.clear_pending_text();
            }
            '\t' => {
                self.clear_pending_text();
                let cols = self.active_grid().cols();
                self.cursor_col = ((self.cursor_col / 8 + 1) * 8).min(cols - 1);
            }
            c if c.is_control() => {}
            printable => self.put_char(printable),
        }
    }

    fn put_char(&mut self, ch: char) {
        // 组合附加标记与变体选择符并入上一单元格的稀疏扩展字素表，不占用新列。
        if is_combining_mark(ch)
            && let Some((prev_r, prev_c)) = self.last_written_cell
        {
            let existing_base = self.active_grid().extended(prev_r, prev_c).map(|ext| {
                (
                    ext.grapheme().to_owned(),
                    ext.hyperlink().map(str::to_owned),
                )
            });
            let (mut grapheme, link) = match existing_base {
                Some((g, l)) => (g, l),
                None => {
                    let base_ch = self
                        .active_grid()
                        .cell(prev_r, prev_c)
                        .map_or(' ', Cell::ch);
                    (base_ch.to_string(), self.active_hyperlink.clone())
                }
            };
            grapheme.push(ch);
            self.active_grid_mut()
                .set_extended(prev_r, prev_c, ExtendedCell::new(grapheme, link));
            return;
        }
        let cols = self.active_grid().cols();
        let width: u8 = if cols > 1 && is_wide_char(ch) { 2 } else { 1 };
        if self.wrap_pending || usize::from(width) > cols - self.cursor_col {
            self.cursor_col = 0;
            self.newline();
        }
        let cell = Cell::from_char(ch, width, self.flags, self.fg, self.bg);
        let row = self.cursor_row;
        let col = self.cursor_col;
        self.active_grid_mut().set_cell(row, col, cell);
        self.last_written_cell = Some((row, col));
        if let Some(uri) = self.active_hyperlink.clone() {
            let ext = ExtendedCell::new(ch.to_string(), Some(uri));
            self.active_grid_mut().set_extended(row, col, ext);
        }
        let end = col + usize::from(width);
        self.wrap_pending = end == cols;
        self.cursor_col = end.min(cols - 1);
    }

    fn clear_pending_text(&mut self) {
        self.wrap_pending = false;
        self.last_written_cell = None;
    }

    fn newline(&mut self) {
        self.clear_pending_text();
        let margins = self.margins[usize::from(self.in_alt)].clone();
        if self.cursor_row == margins.end - 1 {
            let bg = self.bg;
            self.active_grid_mut()
                .shift_lines(margins, LineShift::Scroll, bg);
        } else {
            self.cursor_row = (self.cursor_row + 1).min(self.active_grid().rows() - 1);
        }
    }

    fn reverse_index(&mut self) {
        self.clear_pending_text();
        let margins = self.margins[usize::from(self.in_alt)].clone();
        if self.cursor_row == margins.start {
            let bg = self.bg;
            self.active_grid_mut()
                .shift_lines(margins, LineShift::Insert(1), bg);
        } else {
            self.cursor_row = self.cursor_row.saturating_sub(1);
        }
    }

    fn execute_csi(&mut self, final_ch: char, params: &str, private: bool) {
        if !private && final_ch == 'm' {
            self.apply_sgr(params);
            return;
        }
        let mut fields = params.split(';').map(|s| {
            if s.is_empty() {
                Ok(0)
            } else {
                s.parse::<usize>()
            }
        });
        let (Some(Ok(p1)), Ok(p2)) = (fields.next(), fields.next().unwrap_or(Ok(0))) else {
            return;
        };

        let rows = self.active_grid().rows();
        if private {
            match (p1, final_ch) {
                (1049, 'h') if !self.in_alt => {
                    self.saved_cursor = (self.cursor_row, self.cursor_col, self.wrap_pending);
                    self.in_alt = true;
                    self.margins[1] = 0..rows;
                    self.alt.clear_screen();
                    self.cursor_row = 0;
                    self.cursor_col = 0;
                    self.clear_pending_text();
                }
                (1049, 'l') if self.in_alt => {
                    self.in_alt = false;
                    self.last_written_cell = None;
                    (self.cursor_row, self.cursor_col, self.wrap_pending) = self.saved_cursor;
                    self.primary.invalidate();
                }
                (2026, 'h') => self.sync_update = true,
                (2026, 'l') => self.sync_update = false,
                _ => {}
            }
            return;
        }
        if fields.next().is_some() {
            return;
        }

        let cols = self.active_grid().cols();
        let (row, col, bg) = (self.cursor_row, self.cursor_col, self.bg);
        let count = p1.max(1);
        match final_ch {
            'H' | 'f' => {
                self.cursor_row = p1.saturating_sub(1).min(rows - 1);
                self.cursor_col = p2.saturating_sub(1).min(cols - 1);
            }
            'A' => self.cursor_row = row.saturating_sub(count),
            'B' => self.cursor_row = row.saturating_add(count).min(rows - 1),
            'C' => self.cursor_col = col.saturating_add(count).min(cols - 1),
            'D' => self.cursor_col = col.saturating_sub(count),
            'G' => self.cursor_col = p1.saturating_sub(1).min(cols - 1),
            'd' => self.cursor_row = p1.saturating_sub(1).min(rows - 1),
            'r' => {
                let top = p1.saturating_sub(1);
                let bottom = if p2 == 0 { rows } else { p2 };
                if bottom > rows || (top + 1 >= bottom && !(rows == 1 && top == 0 && bottom == 1)) {
                    return;
                }
                self.margins[usize::from(self.in_alt)] = top..bottom;
                self.cursor_row = 0;
                self.cursor_col = 0;
            }
            'L' | 'M' => {
                let margins = &self.margins[usize::from(self.in_alt)];
                if !margins.contains(&row) {
                    return;
                }
                let end = margins.end;
                let shift = if final_ch == 'L' {
                    LineShift::Insert(count)
                } else {
                    LineShift::Delete(count)
                };
                self.active_grid_mut().shift_lines(row..end, shift, bg);
            }
            'J' => {
                let grid = self.active_grid_mut();
                match p1 {
                    0 => {
                        grid.erase_line(row, col..cols, bg);
                        grid.erase_rows(row + 1..rows, bg);
                    }
                    1 => {
                        grid.erase_rows(0..row, bg);
                        grid.erase_line(row, 0..col + 1, bg);
                    }
                    2 => grid.erase_rows(0..rows, bg),
                    _ => return,
                }
            }
            'K' => {
                let range = match p1 {
                    0 => col..cols,
                    1 => 0..col + 1,
                    2 => 0..cols,
                    _ => return,
                };
                self.active_grid_mut().erase_line(row, range, bg);
            }
            _ => return,
        }
        self.clear_pending_text();
    }

    fn apply_sgr(&mut self, params: &str) {
        let mut fields = params.split(';');
        while let Some(field) = fields.next() {
            let mut parts = field.split(':');
            let code = parts.next().unwrap_or_default();
            let Some(code) = (if code.is_empty() {
                Some(0)
            } else {
                code.parse::<u8>().ok()
            }) else {
                continue;
            };
            let submode = parts.next();
            if matches!(code, 38 | 48 | 58) {
                let color = if let Some(mode) = submode {
                    // Direct colon RGB may include an omitted or default color space.
                    if mode == "2"
                        && parts.clone().count() == 4
                        && !matches!(parts.next(), Some("" | "0"))
                    {
                        continue;
                    }
                    let color = extended_color(mode, &mut parts);
                    color.filter(|_| parts.next().is_none())
                } else {
                    let Some(mode @ ("2" | "5")) = fields.next() else {
                        break;
                    };
                    extended_color(mode, &mut fields)
                };
                match (code, color) {
                    (38, Some(color)) => self.fg = color,
                    (48, Some(color)) => self.bg = color,
                    _ => {}
                }
                continue;
            }
            if submode.is_some() {
                continue;
            }
            match code {
                0 => self.reset_sgr(),
                1 => self.flags = self.flags.union(CellFlags::BOLD),
                3 => self.flags = self.flags.union(CellFlags::ITALIC),
                4 => self.flags = self.flags.union(CellFlags::UNDERLINE),
                7 => self.flags = self.flags.union(CellFlags::INVERSE),
                30..=37 => self.fg = indexed_color(code - 30),
                39 => self.fg = DEFAULT_FG,
                40..=47 => self.bg = indexed_color(code - 40),
                49 => self.bg = DEFAULT_BG,
                90..=97 => self.fg = indexed_color(code - 90 + 8),
                100..=107 => self.bg = indexed_color(code - 100 + 8),
                _ => {}
            }
        }
    }

    fn reset_sgr(&mut self) {
        self.fg = DEFAULT_FG;
        self.bg = DEFAULT_BG;
        self.flags = CellFlags::NONE;
    }

    fn execute_osc(&mut self, buf: &str) {
        let Some((code, rest)) = buf.split_once(';') else {
            return;
        };
        if let Some(custom) = self.osc_handlers.get(code).cloned() {
            custom(rest);
        }
        match code {
            "0" | "2" => self.title = rest.to_owned(),
            // OSC 7 — 语义工作目录路径上报（如 file://host/path）。
            "7" => {
                let trimmed = rest.trim();
                if !trimmed.is_empty() {
                    self.cwd = Some(trimmed.to_owned());
                }
            }
            // OSC 8 ; params ; uri BEL — 开启或关闭超链接区域。
            "8" => {
                if let Some((_, uri)) = rest.split_once(';') {
                    let trimmed = uri.trim();
                    if trimmed.is_empty() {
                        self.active_hyperlink = None;
                    } else if trimmed.starts_with("https://")
                        || trimmed.starts_with("http://")
                        || trimmed.starts_with("mailto:")
                    {
                        self.active_hyperlink = Some(trimmed.to_owned());
                    }
                }
            }
            // OSC 9 / 99 / 777 — 终端桌面通知消息。
            "9" | "99" | "777" => {
                let msg = rest.trim();
                if !msg.is_empty() {
                    self.notifications.push(msg.to_owned());
                }
            }
            // OSC 52 / 5522 — 终端剪贴板写入。
            "52" | "5522" => {
                if let Some((_, b64)) = rest.split_once(';')
                    && let Some(bytes) = decode_base64(b64.trim())
                    && let Ok(text) = String::from_utf8(bytes)
                {
                    self.clipboard_writes.push(text);
                }
            }
            // OSC 133 — 语义 Shell 集成（A=提示符起, B=输入起, C=执行起, D;code=结束退出码）。
            "133" => {
                let mut parts = rest.split(';');
                match parts.next() {
                    Some("A") => self
                        .shell_markers
                        .push(ShellPromptMarker::PromptStart(self.cursor_row)),
                    Some("B") => self
                        .shell_markers
                        .push(ShellPromptMarker::CommandInputStart(self.cursor_row)),
                    Some("C") => self
                        .shell_markers
                        .push(ShellPromptMarker::CommandExecuted(self.cursor_row)),
                    Some("D") => {
                        let code = parts
                            .next()
                            .and_then(|s| s.parse::<i32>().ok())
                            .unwrap_or(0);
                        self.last_exit_code = Some(code);
                        self.shell_markers
                            .push(ShellPromptMarker::CommandFinished(self.cursor_row, code));
                    }
                    _ => {}
                }
            }
            // OSC 7501 — 前台程序状态上报。
            "7501" => {
                let status = rest.trim();
                self.program_status = (!status.is_empty()).then(|| status.to_owned());
            }
            _ => {}
        }
    }
}

fn is_combining_mark(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x200D
    )
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits: u8 = 0;
    for &b in bytes {
        if b == b'=' {
            break;
        }
        if b.is_ascii_whitespace() {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn is_wide_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE6F
            | 0xFF01..=0xFF60
            | 0x1F300..=0x1FAFF
    )
}
