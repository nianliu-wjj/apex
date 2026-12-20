//! Independent terminal keyboard and SGR mouse input encoders.

/// Logical terminal keys encoded into VT/xterm escape sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalKey {
    /// Printable character.
    Char(char),
    /// Carriage return (`\r`).
    Enter,
    /// Backspace (`0x7f`).
    Backspace,
    /// Horizontal tab (`\t`).
    Tab,
    /// Escape (`0x1b`).
    Escape,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow right.
    Right,
    /// Arrow left.
    Left,
    /// Home key.
    Home,
    /// End key.
    End,
    /// PageUp key.
    PageUp,
    /// PageDown key.
    PageDown,
}

/// Mouse button code for SGR (`1006`) terminal mouse reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButtonCode {
    /// Left button (`0`).
    Left = 0,
    /// Middle button (`1`).
    Middle = 1,
    /// Right button (`2`).
    Right = 2,
    /// Scroll wheel up (`64`).
    WheelUp = 64,
    /// Scroll wheel down (`65`).
    WheelDown = 65,
}

/// Encodes a logical key + modifier flags (`ctrl`, `alt`) into wire VT bytes.
#[must_use]
pub fn encode_key(key: TerminalKey, ctrl: bool, alt: bool, app_cursor: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(8);
    if alt {
        out.push(0x1b);
    }
    match key {
        TerminalKey::Char(ch) if ctrl && ch.is_ascii_alphabetic() => {
            let upper = ch.to_ascii_uppercase() as u8;
            out.push(upper - b'A' + 1);
        }
        TerminalKey::Char(ch) => {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        }
        TerminalKey::Enter => out.push(b'\r'),
        TerminalKey::Backspace => out.push(0x7f),
        TerminalKey::Tab => out.push(b'\t'),
        TerminalKey::Escape => out.push(0x1b),
        TerminalKey::Up => out.extend_from_slice(if app_cursor { b"\x1bOA" } else { b"\x1b[A" }),
        TerminalKey::Down => out.extend_from_slice(if app_cursor { b"\x1bOB" } else { b"\x1b[B" }),
        TerminalKey::Right => out.extend_from_slice(if app_cursor { b"\x1bOC" } else { b"\x1b[C" }),
        TerminalKey::Left => out.extend_from_slice(if app_cursor { b"\x1bOD" } else { b"\x1b[D" }),
        TerminalKey::Home => out.extend_from_slice(b"\x1b[H"),
        TerminalKey::End => out.extend_from_slice(b"\x1b[F"),
        TerminalKey::PageUp => out.extend_from_slice(b"\x1b[5~"),
        TerminalKey::PageDown => out.extend_from_slice(b"\x1b[6~"),
    }
    out
}

/// Encodes an SGR-1006 mouse press or release event at 1-based `(col, row)`.
#[must_use]
pub fn encode_mouse_sgr(
    button: MouseButtonCode,
    col_1based: usize,
    row_1based: usize,
    pressed: bool,
) -> Vec<u8> {
    let suffix = if pressed { 'M' } else { 'm' };
    format!(
        "\x1b[<{};{};{}{}",
        button as u8,
        col_1based.max(1),
        row_1based.max(1),
        suffix
    )
    .into_bytes()
}
