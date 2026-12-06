//! State-machine VT/ANSI parser driving primary/alternate [`Grid`] buffers.

use crate::cell::{Cell, CellFlags, ExtendedCell};
use crate::grid::{Grid, TerminalImeOverlay};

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
/// OSC window title, and IME composition overlay.
#[derive(Debug, Clone)]
pub struct TerminalModel {
    primary: Grid,
    alt: Grid,
    in_alt: bool,
    cursor_row: usize,
    cursor_col: usize,
    wrap_pending: bool,
    saved_cursor: (usize, usize, bool),
    fg: u32,
    bg: u32,
    flags: CellFlags,
    title: String,
    active_hyperlink: Option<String>,
    clipboard_writes: Vec<String>,
    state: ParseState,
    utf8_tail: Vec<u8>,
    ime: Option<TerminalImeOverlay>,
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
            wrap_pending: false,
            saved_cursor: (0, 0, false),
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
            flags: CellFlags::NONE,
            title: String::new(),
            active_hyperlink: None,
            clipboard_writes: Vec::new(),
            state: ParseState::Ground,
            utf8_tail: Vec::new(),
            ime: None,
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
        #[cfg(feature = "logging")]
        apex_log::trace!(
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
                self.wrap_pending = false;
            }
            '\n' => self.newline(),
            '\x08' => {
                self.cursor_col = self.cursor_col.saturating_sub(1);
                self.wrap_pending = false;
            }
            '\t' => {
                self.wrap_pending = false;
                let cols = self.active_grid().cols();
                self.cursor_col = ((self.cursor_col / 8 + 1) * 8).min(cols - 1);
            }
            c if c.is_control() => {}
            printable => self.put_char(printable),
        }
    }

    fn put_char(&mut self, ch: char) {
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
        if let Some(uri) = self.active_hyperlink.clone() {
            let ext = ExtendedCell::new(ch.to_string(), Some(uri));
            self.active_grid_mut().set_extended(row, col, ext);
        }
        let end = col + usize::from(width);
        self.wrap_pending = end == cols;
        self.cursor_col = end.min(cols - 1);
    }

    fn newline(&mut self) {
        self.wrap_pending = false;
        let rows = self.active_grid().rows();
        if self.cursor_row + 1 < rows {
            self.cursor_row += 1;
        } else {
            self.active_grid_mut().scroll_up();
        }
    }

    fn execute_csi(&mut self, final_ch: char, params: &str, private: bool) {
        if !private && final_ch == 'm' {
            self.apply_sgr(params);
            return;
        }
        let nums: Vec<usize> = params
            .split(';')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<usize>().ok())
            .collect();

        if private {
            if nums.first().copied() == Some(1049) {
                match final_ch {
                    'h' if !self.in_alt => {
                        self.saved_cursor = (self.cursor_row, self.cursor_col, self.wrap_pending);
                        self.in_alt = true;
                        self.alt.clear_screen();
                        self.cursor_row = 0;
                        self.cursor_col = 0;
                        self.wrap_pending = false;
                    }
                    'l' if self.in_alt => {
                        self.in_alt = false;
                        (self.cursor_row, self.cursor_col, self.wrap_pending) = self.saved_cursor;
                    }
                    _ => {}
                }
            }
            return;
        }

        let rows = self.active_grid().rows();
        let cols = self.active_grid().cols();
        if matches!(final_ch, 'H' | 'f' | 'A' | 'B' | 'C' | 'D') {
            self.wrap_pending = false;
        }
        match final_ch {
            'H' | 'f' => {
                let r = nums.first().copied().unwrap_or(1).saturating_sub(1);
                let c = nums.get(1).copied().unwrap_or(1).saturating_sub(1);
                self.cursor_row = r.min(rows - 1);
                self.cursor_col = c.min(cols - 1);
            }
            'A' => {
                let n = nums.first().copied().unwrap_or(1).max(1);
                self.cursor_row = self.cursor_row.saturating_sub(n);
            }
            'B' => {
                let n = nums.first().copied().unwrap_or(1).max(1);
                self.cursor_row = self.cursor_row.saturating_add(n).min(rows - 1);
            }
            'C' => {
                let n = nums.first().copied().unwrap_or(1).max(1);
                self.cursor_col = self.cursor_col.saturating_add(n).min(cols - 1);
            }
            'D' => {
                let n = nums.first().copied().unwrap_or(1).max(1);
                self.cursor_col = self.cursor_col.saturating_sub(n);
            }
            'J' => {
                if nums.first().copied().unwrap_or(0) == 2 {
                    self.active_grid_mut().clear_screen();
                }
            }
            'K' => {
                let row = self.cursor_row;
                let col = self.cursor_col;
                self.active_grid_mut().clear_line_from(row, col);
            }
            _ => {}
        }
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
        match code {
            "0" | "2" => self.title = rest.to_owned(),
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
            // OSC 52 ; selection ; base64 BEL — 终端安全剪贴板写入请求。
            "52" => {
                if let Some((_, b64)) = rest.split_once(';')
                    && let Some(bytes) = decode_base64(b64.trim())
                    && let Ok(text) = String::from_utf8(bytes)
                {
                    self.clipboard_writes.push(text);
                }
            }
            _ => {}
        }
    }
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
