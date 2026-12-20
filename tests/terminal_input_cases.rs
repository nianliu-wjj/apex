//! Every terminal key, modifier, cursor mode, and SGR mouse button encoding.
use apex::terminal::{MouseButtonCode, TerminalKey, encode_key, encode_mouse_sgr};

#[test]
fn all_keys_and_modifiers_encode_exact_bytes() {
    for (key, expected) in [
        (TerminalKey::Enter, &b"\r"[..]),
        (TerminalKey::Backspace, &b"\x7f"[..]),
        (TerminalKey::Tab, &b"\t"[..]),
        (TerminalKey::Escape, &b"\x1b"[..]),
        (TerminalKey::Home, &b"\x1b[H"[..]),
        (TerminalKey::End, &b"\x1b[F"[..]),
        (TerminalKey::PageUp, &b"\x1b[5~"[..]),
        (TerminalKey::PageDown, &b"\x1b[6~"[..]),
    ] {
        assert_eq!(encode_key(key, false, false, false), expected);
    }
    for (key, suffix) in [
        (TerminalKey::Up, b'A'),
        (TerminalKey::Down, b'B'),
        (TerminalKey::Right, b'C'),
        (TerminalKey::Left, b'D'),
    ] {
        assert_eq!(encode_key(key, false, false, false), [0x1b, b'[', suffix]);
        assert_eq!(encode_key(key, false, false, true), [0x1b, b'O', suffix]);
    }
    assert_eq!(
        encode_key(TerminalKey::Char('z'), true, true, false),
        [0x1b, 26]
    );
    assert_eq!(
        encode_key(TerminalKey::Char('中'), true, false, false),
        "中".as_bytes()
    );
    for button in [
        MouseButtonCode::Left,
        MouseButtonCode::Middle,
        MouseButtonCode::Right,
        MouseButtonCode::WheelUp,
        MouseButtonCode::WheelDown,
    ] {
        for pressed in [false, true] {
            assert_eq!(
                encode_mouse_sgr(button, 0, 0, pressed),
                format!(
                    "\x1b[<{};1;1{}",
                    button as u8,
                    if pressed { 'M' } else { 'm' }
                )
                .into_bytes()
            );
        }
    }
}
