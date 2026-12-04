//! Tests for 12-byte Cell layout, VT/ANSI parsing, bounded scrollback, alt screen, dirty rows, and input codecs.

use apex_terminal::{
    Cell, CellFlags, ExtendedCell, MouseButtonCode, TerminalKey, TerminalModel, encode_key,
    encode_mouse_sgr,
};

#[test]
fn cell_is_exact_12_bytes_and_handles_sparse_extended_table() {
    assert_eq!(std::mem::size_of::<Cell>(), 12);
    let mut term = TerminalModel::new(4, 20, 8);
    term.feed(b"\x1b]0;motty-shell\x07\x1b[1;32mHello\x1b[0m World\r\n\xE4\xB8\xAD\xE6\x96\x87");

    assert_eq!(term.title(), "motty-shell");
    assert_eq!(term.active_grid().row_text(0), "Hello World");
    assert_eq!(term.active_grid().row_text(1), "中文");

    let first = term.active_grid().cell(0, 0);
    assert!(first.is_some());
    if let Some(cell) = first {
        assert_eq!(cell.ch(), 'H');
        assert!(cell.flags().contains(CellFlags::BOLD));
    }
    assert_eq!(term.active_grid().cell(1, 0).map(Cell::width), Some(2));
    assert_eq!(term.active_grid().cell(1, 1).map(Cell::width), Some(0));

    term.active_grid_mut().set_extended(
        0,
        0,
        ExtendedCell::new("H\u{0301}", Some("https://apex.dev".into())),
    );
    assert_eq!(
        term.active_grid()
            .extended(0, 0)
            .map(ExtendedCell::grapheme),
        Some("H\u{0301}")
    );
}

#[test]
fn scrollback_is_bounded_alt_screen_has_zero_scrollback_and_dirty_rows_coalesce() {
    let mut term = TerminalModel::new(3, 10, 4);
    let _ = term.active_grid_mut().take_dirty_rows();

    for idx in 0..10 {
        term.feed(format!("line{idx}\r\n").as_bytes());
    }
    assert_eq!(term.active_grid().scrollback_len(), 4);
    assert_eq!(term.active_grid_mut().take_dirty_rows(), Some((0, 2)));
    assert_eq!(term.active_grid_mut().take_dirty_rows(), None);

    // Switch to alt buffer (`CSI ?1049h`), verify zero scrollback and restoration on exit.
    term.feed(b"\x1b[?1049hALT\r\n1\r\n2\r\n3\r\n4");
    assert!(term.is_alt_screen());
    assert_eq!(term.active_grid().scrollback_len(), 0);

    term.feed(b"\x1b[?1049l");
    assert!(!term.is_alt_screen());
    assert_eq!(term.active_grid().scrollback_len(), 4);
}

#[test]
fn input_codecs_and_ime_overlay_operate_independently() {
    assert_eq!(
        encode_key(TerminalKey::Char('c'), true, false, false),
        vec![3]
    );
    assert_eq!(encode_key(TerminalKey::Up, false, false, false), b"\x1b[A");
    assert_eq!(encode_key(TerminalKey::Up, false, false, true), b"\x1bOA");
    assert_eq!(
        encode_mouse_sgr(MouseButtonCode::Left, 12, 5, true),
        b"\x1b[<0;12;5M"
    );

    let mut term = TerminalModel::new(4, 10, 4);
    term.feed(b"abc");
    term.set_ime_preedit(Some(String::from("拼")));
    assert_eq!(
        term.ime_overlay().map(|o| (o.row(), o.col(), o.preedit())),
        Some((0, 3, "拼"))
    );
    assert_eq!(term.active_grid().row_text(0), "abc");
}
