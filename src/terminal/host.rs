//! NSH `nsh-platform-tui` 对标：普通 UI 树到字符终端的宿主入口。
//!
//! 上游 `crates/nsh-platform-tui/src/app.rs:1619` 把 `render(Frame)` 的结果写入 `draw(Buffer)`，
//! `:481` 的 `draw_terminal` 再按终端能力降级（真彩 → 256 色 → 16 色），`run.rs:27` 以
//! `run_app<TerminalBackend>` 驱动后端。Apex 的 `apex-terminal` 是**模拟器内核**（解析 ANSI、
//! 维护 Grid），本身不提供「宿主自己的 UI 树」入口。
//!
//! 本模块补上宿主侧的三件事：
//!
//! 1. [`TerminalCanvas`]：一个以字符单元为像素的绘制面，提供写文本、填色、画框等 UI 原语；
//! 2. [`render_to_grid`]：把画布内容按脏行写回 [`Grid`]，只触碰变化行；
//! 3. [`TerminalHost`]：把画布、终端尺寸、键盘输入与降级色深串成一个可驱动的宿主状态机。
//!
//! 色深降级遵循上游 `draw_terminal` 的顺序：终端支持真彩则直出，否则量化到 256 色，再否则
//! 量化到 16 色。量化是确定性的，便于逐单元断言。

use crate::terminal::{Cell, CellFlags, Grid};

/// 终端可用的颜色能力。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    /// 16 色（ANSI 基本色）。
    Ansi16,
    /// 256 色（xterm 调色板）。
    Ansi256,
    /// 24 位真彩。
    #[default]
    TrueColor,
}

impl ColorDepth {
    /// 按终端的 `TERM`/`COLORTERM` 环境变量推断能力。
    ///
    /// 与上游一致的判定顺序：`COLORTERM` 含 `truecolor`/`24bit` 视为真彩；`TERM` 含 `256color`
    /// 视为 256 色；其余按 16 色处理。
    #[must_use]
    pub fn detect(term: Option<&str>, colorterm: Option<&str>) -> Self {
        if let Some(colorterm) = colorterm {
            let lower = colorterm.to_ascii_lowercase();
            if lower.contains("truecolor") || lower.contains("24bit") {
                return Self::TrueColor;
            }
        }
        if term.is_some_and(|term| term.to_ascii_lowercase().contains("256color")) {
            return Self::Ansi256;
        }
        Self::Ansi16
    }

    /// 把打包的 `0xRRGGBBAA` 颜色量化到该色深，返回仍为 `0xRRGGBBAA` 的打包值。
    #[must_use]
    pub fn quantize(self, packed: u32) -> u32 {
        let (r, g, b, a) = unpack(packed);
        let (r, g, b) = match self {
            Self::TrueColor => (r, g, b),
            Self::Ansi256 => (
                quantize_to_256_levels(r),
                quantize_to_256_levels(g),
                quantize_to_256_levels(b),
            ),
            Self::Ansi16 => (
                if r >= 128 { 255 } else { 0 },
                if g >= 128 { 255 } else { 0 },
                if b >= 128 { 255 } else { 0 },
            ),
        };
        pack(r, g, b, a)
    }

    /// ANSI SGR 前景色序列，供宿主写入真实终端。
    #[must_use]
    pub fn foreground_sgr(self, packed: u32) -> String {
        let (r, g, b, _) = unpack(self.quantize(packed));
        match self {
            Self::TrueColor => format!("38;2;{r};{g};{b}"),
            Self::Ansi256 => format!("38;5;{}", rgb_to_256_index(r, g, b)),
            Self::Ansi16 => format!("{}", 30 + rgb_to_16_index(r, g, b)),
        }
    }
}

const fn unpack(packed: u32) -> (u8, u8, u8, u8) {
    (
        ((packed >> 24) & 0xFF) as u8,
        ((packed >> 16) & 0xFF) as u8,
        ((packed >> 8) & 0xFF) as u8,
        (packed & 0xFF) as u8,
    )
}

const fn pack(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)
}

/// 把 8 位通道量化到 xterm 256 色使用的 6 级色阶（0, 95, 135, 175, 215, 255）。
const fn quantize_to_256_levels(value: u8) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let mut best = 0usize;
    let mut best_distance = u32::MAX;
    let mut index = 0usize;
    while index < LEVELS.len() {
        let level = LEVELS[index] as i32;
        let delta = level - value as i32;
        let distance = (delta * delta) as u32;
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
        index += 1;
    }
    LEVELS[best]
}

/// 已量化的 RGB 对应的 xterm 256 色索引（16 + 36r + 6g + b）。
fn rgb_to_256_index(r: u8, g: u8, b: u8) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let nearest = |value: u8| -> u8 {
        let mut best = 0u8;
        let mut best_distance = u32::MAX;
        for (index, level) in LEVELS.iter().enumerate() {
            let delta = *level as i32 - value as i32;
            let distance = (delta * delta) as u32;
            if distance < best_distance {
                best_distance = distance;
                best = index as u8;
            }
        }
        best
    };
    let (ri, gi, bi) = (nearest(r), nearest(g), nearest(b));
    // 16（系统色占位）+ 36r + 6g + b，落在 16..=231。
    16 + 36 * ri + 6 * gi + bi
}

/// 量化为 16 色的索引（0..=7 前景色基色）。
fn rgb_to_16_index(r: u8, g: u8, b: u8) -> u8 {
    u8::from(b >= 128) | (u8::from(g >= 128) << 1) | (u8::from(r >= 128) << 2)
}

/// 以字符单元为像素的绘制面。
///
/// 尺寸固定为 `rows × cols`；所有写入都做裁剪，越界坐标被忽略而不是 panic，便于 UI 布局
/// 在终端缩小后继续工作。
#[derive(Debug, Clone)]
pub struct TerminalCanvas {
    rows: usize,
    cols: usize,
    cells: Vec<Vec<Cell>>,
    /// 逐行脏标记，`render_to_grid` 只写回脏行。
    dirty: Vec<bool>,
    fg: u32,
    bg: u32,
    depth: ColorDepth,
}

impl TerminalCanvas {
    /// 创建空白画布。
    #[must_use]
    pub fn new(rows: usize, cols: usize, fg: u32, bg: u32, depth: ColorDepth) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        let blank = Cell::blank(depth.quantize(fg), depth.quantize(bg));
        Self {
            rows,
            cols,
            cells: vec![vec![blank; cols]; rows],
            dirty: vec![true; rows],
            fg,
            bg,
            depth,
        }
    }

    /// 行数。
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// 列数。
    #[must_use]
    pub const fn cols(&self) -> usize {
        self.cols
    }

    /// 当前色深。
    #[must_use]
    pub const fn depth(&self) -> ColorDepth {
        self.depth
    }

    /// 改变色深并重新量化全部单元（终端能力变化时调用）。
    pub fn set_depth(&mut self, depth: ColorDepth) {
        if self.depth == depth {
            return;
        }
        self.depth = depth;
        for row in &mut self.cells {
            for cell in row {
                // 已量化的颜色再次量化是幂等的，因此无需保留原始色值。
                *cell = Cell::from_char(
                    cell.ch(),
                    cell.width(),
                    CellFlags::NONE,
                    depth.quantize(*cell.fg()),
                    depth.quantize(*cell.bg()),
                );
            }
        }
        self.dirty.fill(true);
    }

    /// 调整尺寸，保留左上角重叠区域，新增行标脏。
    pub fn resize(&mut self, rows: usize, cols: usize) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        if rows == self.rows && cols == self.cols {
            return;
        }
        let blank = Cell::blank(self.depth.quantize(self.fg), self.depth.quantize(self.bg));
        let mut cells = vec![vec![blank; cols]; rows];
        for (dst_row, src_row) in cells.iter_mut().zip(self.cells.iter()) {
            for (dst, src) in dst_row.iter_mut().zip(src_row.iter()) {
                *dst = *src;
            }
        }
        self.cells = cells;
        self.rows = rows;
        self.cols = cols;
        self.dirty = vec![true; rows];
    }

    /// 用当前背景色清屏。
    pub fn clear(&mut self) {
        let blank = Cell::blank(self.depth.quantize(self.fg), self.depth.quantize(self.bg));
        for row in &mut self.cells {
            row.fill(blank);
        }
        self.dirty.fill(true);
    }

    /// 在 `(row, col)` 写入一个字符；宽字符占两格，第二格被覆盖为占位。
    pub fn put(&mut self, row: usize, col: usize, ch: char, width: u8, fg: u32, bg: u32) {
        if row >= self.rows || col >= self.cols {
            return;
        }
        let cell = Cell::from_char(
            ch,
            width,
            CellFlags::NONE,
            self.depth.quantize(fg),
            self.depth.quantize(bg),
        );
        self.cells[row][col] = cell;
        self.dirty[row] = true;
    }

    /// 在 `(row, col)` 起写入字符串，超出右边界的部分被裁剪。
    ///
    /// 返回实际写入的列数。
    pub fn put_str(&mut self, row: usize, col: usize, text: &str, fg: u32, bg: u32) -> usize {
        if row >= self.rows {
            return 0;
        }
        let mut cursor = col;
        for ch in text.chars() {
            let width = if ch.is_ascii() { 1 } else { 2 };
            if cursor + usize::from(width) > self.cols {
                break;
            }
            self.put(row, cursor, ch, width, fg, bg);
            cursor += usize::from(width);
        }
        cursor.saturating_sub(col)
    }

    /// 用指定颜色填充矩形区域。
    pub fn fill(&mut self, row: usize, col: usize, height: usize, width: usize, bg: u32) {
        let fg = self.fg;
        for r in row..row.saturating_add(height).min(self.rows) {
            for c in col..col.saturating_add(width).min(self.cols) {
                self.put(r, c, ' ', 1, fg, bg);
            }
        }
    }

    /// 用制表符绘制单线边框。
    pub fn draw_box(&mut self, row: usize, col: usize, height: usize, width: usize, fg: u32) {
        if height < 2 || width < 2 {
            return;
        }
        let bg = self.bg;
        let bottom = row + height - 1;
        let right = col + width - 1;
        self.put(row, col, '┌', 1, fg, bg);
        self.put(row, right, '┐', 1, fg, bg);
        self.put(bottom, col, '└', 1, fg, bg);
        self.put(bottom, right, '┘', 1, fg, bg);
        for c in (col + 1)..right {
            self.put(row, c, '─', 1, fg, bg);
            self.put(bottom, c, '─', 1, fg, bg);
        }
        for r in (row + 1)..bottom {
            self.put(r, col, '│', 1, fg, bg);
            self.put(r, right, '│', 1, fg, bg);
        }
    }

    /// 读取单元，越界返回 `None`。
    #[must_use]
    pub fn cell(&self, row: usize, col: usize) -> Option<Cell> {
        self.cells.get(row)?.get(col).copied()
    }

    /// 把一整行渲染成纯文本（用于测试与日志）。
    #[must_use]
    pub fn row_text(&self, row: usize) -> String {
        self.cells
            .get(row)
            .map(|row| row.iter().map(|cell| cell.ch()).collect())
            .unwrap_or_default()
    }

    /// 是否存在待写回的脏行。
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.dirty.iter().any(|dirty| *dirty)
    }
}

/// 把画布中变化的行写回终端 `Grid`，返回写入的行数。
///
/// 只触碰脏行，因此稳定界面不会产生重复写入。写入完成后清除脏标记。
pub fn render_to_grid(canvas: &mut TerminalCanvas, grid: &mut Grid) -> usize {
    let rows = canvas.rows().min(grid.rows());
    let cols = canvas.cols().min(grid.cols());
    let mut written = 0usize;
    for row in 0..rows {
        if !canvas.dirty[row] {
            continue;
        }
        for col in 0..cols {
            if let Some(cell) = canvas.cell(row, col) {
                grid.set_cell(row, col, cell);
            }
        }
        written += 1;
    }
    canvas.dirty.fill(false);
    written
}

/// 终端宿主的键盘输入处理结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostInput {
    /// 输入被宿主丢弃（例如未识别的按键）。
    Ignored,
    /// 应当写入终端的字节序列。
    Bytes(Vec<u8>),
    /// 请求退出宿主。
    Quit,
}

/// 终端宿主状态机：画布 + 尺寸 + 色深 + 输入解码。
#[derive(Debug, Clone)]
pub struct TerminalHost {
    canvas: TerminalCanvas,
    depth: ColorDepth,
}

impl TerminalHost {
    /// 按终端尺寸与色深创建宿主。
    #[must_use]
    pub fn new(rows: usize, cols: usize, fg: u32, bg: u32, depth: ColorDepth) -> Self {
        Self {
            canvas: TerminalCanvas::new(rows, cols, fg, bg, depth),
            depth,
        }
    }

    /// 当前画布（可变），供 UI 渲染阶段写入。
    pub fn canvas_mut(&mut self) -> &mut TerminalCanvas {
        &mut self.canvas
    }

    /// 当前画布（只读）。
    #[must_use]
    pub const fn canvas(&self) -> &TerminalCanvas {
        &self.canvas
    }

    /// 当前色深。
    #[must_use]
    pub const fn depth(&self) -> ColorDepth {
        self.depth
    }

    /// 终端能力变化时更新色深。
    pub fn set_depth(&mut self, depth: ColorDepth) {
        self.depth = depth;
        self.canvas.set_depth(depth);
    }

    /// 终端窗口尺寸变化时调整画布。
    pub fn resize(&mut self, rows: usize, cols: usize) {
        self.canvas.resize(rows, cols);
    }

    /// 把当前画布提交到终端模拟器。
    pub fn present(&mut self, grid: &mut Grid) -> usize {
        render_to_grid(&mut self.canvas, grid)
    }

    /// 解码一个按键。`ctrl` 表示 Ctrl 组合键。
    ///
    /// 遵循常见 TUI 约定：`Ctrl+Q` 退出，方向键发出 CSI 序列，可打印字符直出 UTF-8。
    #[must_use]
    pub fn decode_key(&self, key: HostKey, ctrl: bool) -> HostInput {
        if ctrl {
            return match key {
                HostKey::Char('q') | HostKey::Char('Q') => HostInput::Quit,
                HostKey::Char(ch) if ch.is_ascii_alphabetic() => {
                    let code = (ch.to_ascii_uppercase() as u8) & 0x1F;
                    HostInput::Bytes(vec![code])
                }
                _ => HostInput::Ignored,
            };
        }
        match key {
            HostKey::Char(ch) => {
                let mut buf = [0u8; 4];
                HostInput::Bytes(ch.encode_utf8(&mut buf).as_bytes().to_vec())
            }
            HostKey::Enter => HostInput::Bytes(vec![b'\r']),
            HostKey::Tab => HostInput::Bytes(vec![b'\t']),
            HostKey::Backspace => HostInput::Bytes(vec![0x7F]),
            HostKey::Escape => HostInput::Bytes(vec![0x1B]),
            HostKey::Up => HostInput::Bytes(b"\x1b[A".to_vec()),
            HostKey::Down => HostInput::Bytes(b"\x1b[B".to_vec()),
            HostKey::Right => HostInput::Bytes(b"\x1b[C".to_vec()),
            HostKey::Left => HostInput::Bytes(b"\x1b[D".to_vec()),
        }
    }
}

/// 宿主需要处理的按键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKey {
    /// 可打印字符。
    Char(char),
    /// 回车。
    Enter,
    /// 制表符。
    Tab,
    /// 退格。
    Backspace,
    /// Esc。
    Escape,
    /// 上方向键。
    Up,
    /// 下方向键。
    Down,
    /// 右方向键。
    Right,
    /// 左方向键。
    Left,
}
