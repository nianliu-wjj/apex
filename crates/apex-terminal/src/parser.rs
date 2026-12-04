//! State-machine VT/ANSI parser driving primary/alternate [`Grid`] buffers.

use crate::cell::{Cell, CellFlags};
use crate::grid::{Grid, TerminalImeOverlay};

const DEFAULT_FG: u32 = 0xE6ED_F3FF;
const DEFAULT_BG: u32 = 0x0D11_17FF;

const ANSI_PALETTE: [u32; 8] = [
    0x161B_22FF, // black
    0xF851_49FF, // red
    0x3FB9_50FF, // green
    0xD299_22FF, // yellow
    0x58A6_FFFF, // blue
    0xBC8C_FFFF, // magenta
    0x39C5_CFFF, // cyan
    0xE6ED_F3FF, // white
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParseState {
    Ground,
    Escape,
    Csi { params: String, private: bool },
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
    saved_cursor: (usize, usize),
    fg: u32,
    bg: u32,
    flags: CellFlags,
    title: String,
    state: ParseState,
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
            saved_cursor: (0, 0),
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
            flags: CellFlags::NONE,
            title: String::new(),
            state: ParseState::Ground,
            ime: None,
        }
    }

    /// Feeds raw VT/UTF-8 bytes from a PTY or test stream into the parser state machine.
    pub fn feed(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        for ch in text.chars() {
            self.step(ch);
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
                } else if ch.is_ascii_digit() || ch == ';' {
                    params.push(ch);
                    self.state = ParseState::Csi { params, private };
                } else {
                    self.execute_csi(ch, &params, private);
                    self.state = ParseState::Ground;
                }
            }
            ParseState::Osc { mut buf } => {
                if ch == '\x07' {
                    if let Some((_, title)) = buf.split_once(';') {
                        self.title = title.to_owned();
                    }
                    self.state = ParseState::Ground;
                } else if buf.len() < 512 {
                    buf.push(ch);
                    self.state = ParseState::Osc { buf };
                }
            }
        }
    }

    fn handle_ground(&mut self, ch: char) {
        match ch {
            '\x1b' => self.state = ParseState::Escape,
            '\r' => self.cursor_col = 0,
            '\n' => self.newline(),
            '\x08' => self.cursor_col = self.cursor_col.saturating_sub(1),
            '\t' => {
                let cols = self.active_grid().cols();
                self.cursor_col = ((self.cursor_col / 8 + 1) * 8).min(cols - 1);
            }
            c if c.is_control() => {}
            printable => self.put_char(printable),
        }
    }

    fn put_char(&mut self, ch: char) {
        let cols = self.active_grid().cols();
        let width: u8 = if is_wide_char(ch) { 2 } else { 1 };
        if self.cursor_col + usize::from(width) > cols {
            self.cursor_col = 0;
            self.newline();
        }
        let cell = Cell::from_char(ch, width, self.flags, self.fg, self.bg);
        let row = self.cursor_row;
        let col = self.cursor_col;
        self.active_grid_mut().set_cell(row, col, cell);
        if width == 2 && col + 1 < cols {
            let continuation = Cell::from_char(' ', 0, self.flags, self.fg, self.bg);
            self.active_grid_mut().set_cell(row, col + 1, continuation);
        }
        self.cursor_col = (col + usize::from(width)).min(cols);
        if self.cursor_col >= cols {
            self.cursor_col = cols - 1;
        }
    }

    fn newline(&mut self) {
        let rows = self.active_grid().rows();
        if self.cursor_row + 1 < rows {
            self.cursor_row += 1;
        } else {
            self.active_grid_mut().scroll_up();
        }
    }

    fn execute_csi(&mut self, final_ch: char, params: &str, private: bool) {
        let nums: Vec<usize> = params
            .split(';')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<usize>().ok())
            .collect();

        if private {
            if nums.first().copied() == Some(1049) {
                match final_ch {
                    'h' => {
                        self.saved_cursor = (self.cursor_row, self.cursor_col);
                        self.in_alt = true;
                        self.alt.clear_screen();
                        self.cursor_row = 0;
                        self.cursor_col = 0;
                    }
                    'l' => {
                        self.in_alt = false;
                        (self.cursor_row, self.cursor_col) = self.saved_cursor;
                    }
                    _ => {}
                }
            }
            return;
        }

        let rows = self.active_grid().rows();
        let cols = self.active_grid().cols();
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
                self.cursor_row = (self.cursor_row + n).min(rows - 1);
            }
            'C' => {
                let n = nums.first().copied().unwrap_or(1).max(1);
                self.cursor_col = (self.cursor_col + n).min(cols - 1);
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
            'm' => self.apply_sgr(&nums),
            _ => {}
        }
    }

    fn apply_sgr(&mut self, params: &[usize]) {
        if params.is_empty() {
            self.reset_sgr();
            return;
        }
        for &code in params {
            match code {
                0 => self.reset_sgr(),
                1 => self.flags = self.flags.union(CellFlags::BOLD),
                3 => self.flags = self.flags.union(CellFlags::ITALIC),
                4 => self.flags = self.flags.union(CellFlags::UNDERLINE),
                7 => self.flags = self.flags.union(CellFlags::INVERSE),
                30..=37 => self.fg = ANSI_PALETTE[code - 30],
                39 => self.fg = DEFAULT_FG,
                40..=47 => self.bg = ANSI_PALETTE[code - 40],
                49 => self.bg = DEFAULT_BG,
                _ => {}
            }
        }
    }

    fn reset_sgr(&mut self) {
        self.fg = DEFAULT_FG;
        self.bg = DEFAULT_BG;
        self.flags = CellFlags::NONE;
    }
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
