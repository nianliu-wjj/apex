//! Terminal transport boundaries, input encoding, and bounded retention.

use apex::terminal::{
    Cell, CircularList, MouseButtonCode, TerminalKey, TerminalModel, encode_key, encode_mouse_sgr,
};

#[test]
fn utf8_and_control_sequences_survive_every_transport_split() {
    let stream =
        b"\x1b]0;\xe7\xbb\x88\xe7\xab\xaf\x07\x1b[1mA\xe4\xb8\xad\x1b[0m\r\n\xf0\x9f\x98\x80";
    for split in 0..=stream.len() {
        let mut term = TerminalModel::new(3, 10, 0);
        term.feed(&stream[..split]);
        term.feed(&[]);
        term.feed(&stream[split..]);
        assert_eq!(term.title(), "\u{7ec8}\u{7aef}", "split {split}");
        assert_eq!(term.active_grid().row_text(0), "A\u{4e2d}", "split {split}");
        assert_eq!(term.active_grid().row_text(1), "\u{1f600}", "split {split}");
        assert_eq!(term.active_grid().cell(0, 1).map(Cell::width), Some(2));
    }
    let mut term = TerminalModel::new(2, 16, 0);
    term.feed(b"Q\xe2\x82");
    assert_eq!(term.active_grid().row_text(0), "Q");
    term.feed(b"x\xffz");
    assert_eq!(term.active_grid().row_text(0), "Q\u{fffd}x\u{fffd}z");
}

#[test]
fn key_variants_and_mouse_release_have_exact_wire_encoding() {
    use TerminalKey::*;
    let keys: &[(TerminalKey, &[u8])] = &[
        (Enter, b"\r"),
        (Backspace, b"\x7f"),
        (Tab, b"\t"),
        (Escape, b"\x1b"),
        (Home, b"\x1b[H"),
        (End, b"\x1b[F"),
        (PageUp, b"\x1b[5~"),
        (PageDown, b"\x1b[6~"),
    ];
    for &(key, expected) in keys {
        assert_eq!(encode_key(key, false, false, false), expected);
    }
    for (key, suffix) in [(Up, b'A'), (Down, b'B'), (Right, b'C'), (Left, b'D')] {
        assert_eq!(encode_key(key, false, false, false), [0x1b, b'[', suffix]);
        assert_eq!(
            encode_key(key, false, true, true),
            [0x1b, 0x1b, b'O', suffix]
        );
    }
    assert_eq!(encode_key(Char('Z'), true, true, false), [0x1b, 26]);
    assert_eq!(
        encode_key(Char('\u{4e2d}'), true, false, false),
        "\u{4e2d}".as_bytes()
    );
    assert_eq!(
        encode_mouse_sgr(MouseButtonCode::Right, 0, 0, false),
        b"\x1b[<2;1;1m"
    );
}

#[test]
fn ring_overwrites_only_the_oldest_and_reuses_storage_after_clear() {
    let mut disabled = CircularList::with_capacity(0);
    assert_eq!(disabled.push(42), Some(42));
    assert_eq!(disabled.get(0), None);
    let mut ring = CircularList::with_capacity(2);
    assert_eq!(ring.push(1), None);
    assert_eq!(ring.push(2), None);
    assert_eq!(ring.push(3), Some(1));
    assert_eq!(ring.push(4), Some(2));
    assert_eq!(
        (ring.get(0), ring.get(1), ring.get(2)),
        (Some(&3), Some(&4), None)
    );
    ring.clear();
    assert!(ring.is_empty());
    assert_eq!(ring.capacity(), 2);
    assert_eq!(ring.push(5), None);
    assert_eq!(ring.get(0), Some(&5));
}
